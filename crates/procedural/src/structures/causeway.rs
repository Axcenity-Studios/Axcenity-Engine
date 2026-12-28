//! Riprap: rough stone laid down an embankment's sides, from the road's
//! edge to where the side meets the ground, as a causeway over wetland or
//! shallow water has.
//!
//! Apply fills an embankment's sides from the road's edge down 1 unit in
//! [`SKIRT_RUN`] to the ground. The stone lies on that slope: its foot is
//! found where the ground stands above the slope, so it's the same
//! before Apply (the slope meets the old ground) and after it (the ground
//! leaves the slope there).
//!
//! Over that bedding lie loose stones of broken quarry rock (a few blocks,
//! each a box with corners and edges broken off by flat cuts, made once
//! and reused), packed down the slope from a strip of soil at its top, in
//! graded sizes of 0.25 to 0.7 m with a row of the biggest along its
//! foot, drawn in photographed granite in three tones where the project
//! has its materials ([`RIPRAP_STONE_TONES`]). They're laid in
//! sections along the road, each with simpler copies made of each stone's
//! own simpler copy, so a section far away draws a few triangles a stone
//! and remaking the road never simplifies the whole mesh.

use std::collections::HashMap;
use std::sync::OnceLock;

use axcenity_core::{Color3, Material};
use axcenity_mesh_edit::profile::Body;
use glam::{DVec2, DVec3};

use super::shapes::{Frame, frame_at, loft};
use super::{ground_beside, piece, put};
use crate::debris::{DebrisMesh, DebrisRecipe, Detail, Environment, Kind};
use crate::elevation::{LONGEST_SKIRT, SKIRT_RUN};
use crate::paths::PathSettings;
use crate::roads::{Copied, Piece};

/// Strips the bedding is laid in down the slope, so it can be rough
/// (the stones over it hide most of it).
const STRIPS: usize = 4;
/// Units the stone stands above the slope and reaches under it.
const ABOVE: f64 = 0.5;
const UNDER: f64 = 0.5;
/// The most units a stone's corner is moved.
const ROUGH: f64 = 0.35;
/// The least slope (units out) worth laying stone on.
const SHORTEST: f64 = 1.0;
/// Units the ground may stand above the slope and still be on it.
const ON_SLOPE: f64 = 0.2;
/// Units of soil down the slope from the road's edge before the stone
/// starts (0.7 m): where the guardrail's posts stand.
const SOIL: f64 = 2.0;

/// Metres to units (a unit is 0.35 m).
const M: f64 = 1.0 / 0.35;
/// How many different stones there are (a gabion's rounded ones,
/// riprap's broken quarry ones), and how far apart (units) their
/// places are along the road and out down the slope (each other row
/// shifted half a place along): close enough for neighbours to touch
/// and overlap, so no slope shows between them.
const STONE_LOOKS: u64 = 6;
const QUARRY_LOOKS: u64 = 8;
const ALONG_STEP: f64 = 0.34 * M;
const OUT_STEP: f64 = 0.28 * M;
/// Stones' sizes (their longest side) on the slope, graded from 0.25 to
/// 0.7 m (more middling ones than either end), and along its foot.
const SLOPE_STONES: (f64, f64) = (0.25 * M, 0.7 * M);
const FOOT_STONES: (f64, f64) = (0.55 * M, 0.75 * M);
/// The smaller stones (0.16 to 0.28 m) filling the gaps where three
/// stones meet.
const FILLERS: (f64, f64) = (0.16 * M, 0.28 * M);
/// The share of a stone's height sunk into the slope.
const SUNK: f64 = 0.35;
/// The most stones a road lays.
const MOST_STONES: usize = 60_000;
/// Units along the road a section of stones covers (on one side).
const SECTION: f64 = 10.0;
/// Triangles of each of a gabion's rounded stones at each level,
/// simplified once from the debris generator's rock.
const STONE_TRIANGLES: [usize; 3] = [80, 32, 12];
/// Flat cuts that break a quarry stone's box at its nearest and middle
/// levels (its farthest is the eight faces between its furthest
/// corners each way), and how far in from its middle each cuts (a box
/// half a unit across, its corners 0.87 out).
const QUARRY_CUTS: [usize; 2] = [16, 2];
const CUT_DEPTH: (f64, f64) = (0.22, 0.46);
/// A quarry stone's height for its longest side across (1): blocky, a
/// little flat.
const QUARRY_HEIGHT: f64 = 0.75;
/// Units of the road's texture coordinates a copy of a material covers
/// (a road's material repeats every 8).
const UV_UNITS: f64 = 8.0;

/// The bedding under the stones, dark as the gaps between them are, the
/// soil at its top, and the stones where the project has no photograph
/// for them (the material file replaces the colour).
const RIPRAP: Color3 = Color3::new(0.27, 0.25, 0.22);
const SOIL_COLOR: Color3 = Color3::new(0.29, 0.22, 0.15);
const STONES: Color3 = Color3::new(0.55, 0.54, 0.51);

/// The material file the stones are drawn in: photographed granite,
/// written into a project by the editor once a road lays riprap. Without
/// it they're drawn in grey Granite.
pub const RIPRAP_STONE_MATERIAL: &str = "assets/materials/RiprapStone.material.json";
/// The stones' three tones: light grey, mid grey (quarry granite is
/// mostly grey), and the granite's warm brown as photographed (one stone
/// in two, three in ten and one in five).
pub const RIPRAP_STONE_TONES: [&str; 3] = [
    RIPRAP_STONE_MATERIAL,
    "assets/materials/RiprapStone Grey.material.json",
    "assets/materials/RiprapStone Brown.material.json",
];
/// The material file the bedding under the stones is drawn in: the
/// architecture library's pea gravel, darkened, written into a project by
/// the editor with the stones' material. Without it the bedding is dark
/// Granite.
pub const RIPRAP_BEDDING_MATERIAL: &str = "assets/materials/RiprapBedding.material.json";

/// A stone at each of its levels of detail, fitted into a unit box round
/// the origin, longest side 1.
pub(super) type Stone = [StoneMesh; 3];

/// A stone's mesh, with which side of its box each corner's photograph is
/// projected from (0, 1, 2: X, Y, Z). Every triangle takes the side it
/// faces most, and a corner shared by triangles facing different sides
/// is split, so no triangle mixes two sides' coordinates and smears the
/// photograph across itself.
pub(super) struct StoneMesh {
    mesh: DebrisMesh,
    sides: Vec<u8>,
}

impl StoneMesh {
    fn of(mesh: &DebrisMesh) -> Self {
        let mut out = StoneMesh {
            mesh: DebrisMesh::default(),
            sides: Vec::new(),
        };
        let mut made: HashMap<(u32, u8), u32> = HashMap::new();
        for triangle in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| {
                let p = mesh.positions[triangle[k] as usize];
                DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
            });
            let facing = (b - a).cross(c - a).abs();
            let side = if facing.y >= facing.x && facing.y >= facing.z {
                1
            } else if facing.x >= facing.z {
                0
            } else {
                2
            };
            for &i in triangle {
                let index = *made.entry((i, side)).or_insert_with(|| {
                    let i = i as usize;
                    out.mesh.positions.push(mesh.positions[i]);
                    out.mesh.normals.push(mesh.normals[i]);
                    out.mesh
                        .uvs
                        .push(mesh.uvs.get(i).copied().unwrap_or_default());
                    out.sides.push(side);
                    out.sides.len() as u32 - 1
                });
                out.mesh.indices.push(index);
            }
        }
        out
    }
}

/// The debris generator's rocks at their levels: made once.
pub(super) fn stone_shapes() -> &'static [Stone] {
    static SHAPES: OnceLock<Vec<Stone>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        (0..STONE_LOOKS)
            .map(|seed| {
                let mut recipe = DebrisRecipe::new(Kind::Rock, Environment::Forest);
                recipe.seed = seed + 1;
                recipe.detail = Detail::Low;
                let rock = crate::debris::generate(&recipe);
                // Its middle copy (432 triangles), simplified from there:
                // a better shape at each level than its simplest copy's.
                let mut mesh = rock
                    .levels
                    .get(1)
                    .or(rock.levels.last())
                    .cloned()
                    .unwrap_or_default();
                let (low, high) = mesh.positions.iter().fold(
                    ([f32::MAX; 3], [f32::MIN; 3]),
                    |(mut low, mut high), p| {
                        for k in 0..3 {
                            low[k] = low[k].min(p[k]);
                            high[k] = high[k].max(p[k]);
                        }
                        (low, high)
                    },
                );
                let longest = (0..3).map(|k| high[k] - low[k]).fold(1e-6, f32::max);
                for p in &mut mesh.positions {
                    for k in 0..3 {
                        p[k] = (p[k] - (low[k] + high[k]) / 2.0) / longest;
                    }
                }
                let simpler = |target: usize| simplified(&mesh, target);
                STONE_TRIANGLES.map(|target| StoneMesh::of(&simpler(target)))
            })
            .collect()
    })
}

/// Broken quarry stones at their levels: made once. Each is a box with
/// [`QUARRY_CUTS`] corners and edges broken off by flat cuts, so its
/// faces are flat and its edges sharp, fitted into a unit box round the
/// origin (longest side across 1, [`QUARRY_HEIGHT`] tall).
pub(super) fn quarry_shapes() -> &'static [Stone] {
    static SHAPES: OnceLock<Vec<Stone>> = OnceLock::new();
    SHAPES.get_or_init(|| {
        (0..QUARRY_LOOKS)
            .map(|seed| {
                let near = broken_block(seed, QUARRY_CUTS[0]);
                let middle = broken_block(seed, QUARRY_CUTS[1]);
                let far = furthest_corners(&near);
                [near, middle, far].map(|faces| StoneMesh::of(&flat_mesh(&fitted(faces))))
            })
            .collect()
    })
}

/// A box half a unit across with `cuts` flat cuts through it, each
/// keeping what's within a roll of [`CUT_DEPTH`] of its middle along a
/// rolled way: its faces' corners, anticlockwise seen from outside. The
/// same cuts in the same order for `seed` whatever `cuts` is.
fn broken_block(seed: u64, cuts: usize) -> Vec<Vec<DVec3>> {
    let corner = |x: f64, y: f64, z: f64| DVec3::new(x, y, z) * 0.5;
    let mut faces: Vec<Vec<DVec3>> = vec![
        vec![
            corner(1., -1., -1.),
            corner(1., 1., -1.),
            corner(1., 1., 1.),
            corner(1., -1., 1.),
        ],
        vec![
            corner(-1., -1., -1.),
            corner(-1., -1., 1.),
            corner(-1., 1., 1.),
            corner(-1., 1., -1.),
        ],
        vec![
            corner(-1., 1., -1.),
            corner(-1., 1., 1.),
            corner(1., 1., 1.),
            corner(1., 1., -1.),
        ],
        vec![
            corner(-1., -1., -1.),
            corner(1., -1., -1.),
            corner(1., -1., 1.),
            corner(-1., -1., 1.),
        ],
        vec![
            corner(-1., -1., 1.),
            corner(1., -1., 1.),
            corner(1., 1., 1.),
            corner(-1., 1., 1.),
        ],
        vec![
            corner(-1., -1., -1.),
            corner(-1., 1., -1.),
            corner(1., 1., -1.),
            corner(1., -1., -1.),
        ],
    ];
    for k in 0..cuts {
        let r = |n: u64| roll(seed + 100, k as i64, 0, n);
        let z = 2.0 * r(0) - 1.0;
        let around = std::f64::consts::TAU * r(1);
        let way = DVec3::new(
            (1.0 - z * z).sqrt() * around.cos(),
            z,
            (1.0 - z * z).sqrt() * around.sin(),
        );
        let depth = CUT_DEPTH.0 + (CUT_DEPTH.1 - CUT_DEPTH.0) * r(2);
        faces = cut(&faces, way, depth);
    }
    faces
}

/// `faces` (a convex solid's) cut by the plane `way · p = depth`, keeping
/// the side toward its middle and closing the cut with a new face.
fn cut(faces: &[Vec<DVec3>], way: DVec3, depth: f64) -> Vec<Vec<DVec3>> {
    let mut kept = Vec::new();
    let mut on_cut: Vec<DVec3> = Vec::new();
    for face in faces {
        let mut out = Vec::new();
        for (i, &a) in face.iter().enumerate() {
            let b = face[(i + 1) % face.len()];
            let (da, db) = (way.dot(a) - depth, way.dot(b) - depth);
            if da <= 0.0 {
                out.push(a);
            }
            if (da < 0.0) != (db < 0.0) && (da - db).abs() > 1e-12 {
                let p = a + (b - a) * (da / (da - db));
                out.push(p);
                on_cut.push(p);
            }
        }
        if out.len() >= 3 {
            kept.push(out);
        }
    }
    // Nothing cut off (or all of it): as it was.
    if on_cut.len() < 3 || kept.is_empty() {
        return faces.to_vec();
    }
    let middle = on_cut.iter().copied().sum::<DVec3>() / on_cut.len() as f64;
    let u = way.any_orthonormal_vector();
    let v = way.cross(u);
    // Round the cut anticlockwise seen from outside (along `way`).
    on_cut.sort_by(|a, b| {
        let (pa, pb) = (*a - middle, *b - middle);
        pa.dot(v)
            .atan2(pa.dot(u))
            .total_cmp(&pb.dot(v).atan2(pb.dot(u)))
    });
    on_cut.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if on_cut.len() >= 3 {
        kept.push(on_cut);
    }
    kept
}

/// The eight faces between a solid's furthest corners along each axis
/// each way: its simplest copy.
fn furthest_corners(faces: &[Vec<DVec3>]) -> Vec<Vec<DVec3>> {
    let corners: Vec<DVec3> = faces.iter().flatten().copied().collect();
    let furthest = |way: DVec3| {
        corners
            .iter()
            .copied()
            .max_by(|a, b| a.dot(way).total_cmp(&b.dot(way)))
            .unwrap_or(way * 0.5)
    };
    let [xp, xn, yp, yn, zp, zn] = [
        DVec3::X,
        -DVec3::X,
        DVec3::Y,
        -DVec3::Y,
        DVec3::Z,
        -DVec3::Z,
    ]
    .map(furthest);
    let mut out = Vec::new();
    for (a, b) in [(xp, zp), (zp, xn), (xn, zn), (zn, xp)] {
        out.push(vec![a, yp, b]);
        out.push(vec![b, yn, a]);
    }
    // Wound to face out (as the box's were).
    for face in &mut out {
        let normal = (face[1] - face[0]).cross(face[2] - face[0]);
        let middle = (face[0] + face[1] + face[2]) / 3.0;
        if normal.dot(middle) < 0.0 {
            face.reverse();
        }
    }
    out
}

/// `faces` moved to the middle of their box and scaled to its longest
/// side across 1 and [`QUARRY_HEIGHT`] tall.
fn fitted(mut faces: Vec<Vec<DVec3>>) -> Vec<Vec<DVec3>> {
    let (low, high) = faces
        .iter()
        .flatten()
        .fold((DVec3::MAX, DVec3::MIN), |(l, h), p| (l.min(*p), h.max(*p)));
    let size = (high - low).max(DVec3::splat(1e-6));
    let scale = DVec3::new(
        1.0 / size.x.max(size.z),
        QUARRY_HEIGHT / size.y,
        1.0 / size.x.max(size.z),
    );
    for p in faces.iter_mut().flatten() {
        *p = (*p - (low + high) / 2.0) * scale;
    }
    faces
}

/// `faces` as a mesh, each face flat (its own corners, facing its way).
fn flat_mesh(faces: &[Vec<DVec3>]) -> DebrisMesh {
    let mut mesh = DebrisMesh::default();
    for face in faces {
        let normal = face.windows(2).map(|w| w[0].cross(w[1])).sum::<DVec3>()
            + face[face.len() - 1].cross(face[0]);
        let normal = normal.normalize_or_zero();
        let base = mesh.positions.len() as u32;
        for p in face {
            mesh.positions.push([p.x as f32, p.y as f32, p.z as f32]);
            mesh.normals
                .push([normal.x as f32, normal.y as f32, normal.z as f32]);
            mesh.uvs.push([0.0, 0.0]);
        }
        for i in 1..face.len() as u32 - 1 {
            mesh.indices.extend([base, base + i, base + i + 1]);
        }
    }
    mesh
}

/// `mesh` simplified to about `target` triangles (as it is when it has
/// no more), keeping only the corners they use.
fn simplified(mesh: &DebrisMesh, target: usize) -> DebrisMesh {
    if mesh.triangles() <= target {
        return mesh.clone();
    }
    // Shape alone: a far stone's shading follows its few faces anyway.
    let indices =
        axcenity_assets::simplify_triangles(&mesh.positions, &[], &[], &mesh.indices, target, 0.25);
    let mut kept = vec![u32::MAX; mesh.positions.len()];
    let mut out = DebrisMesh::default();
    for &i in &indices {
        let i = i as usize;
        if kept[i] == u32::MAX {
            kept[i] = out.positions.len() as u32;
            out.positions.push(mesh.positions[i]);
            out.normals.push(mesh.normals[i]);
            out.uvs.push(mesh.uvs.get(i).copied().unwrap_or_default());
        }
        out.indices.push(kept[i]);
    }
    out
}

/// A number from 0 to 1 for the stone place (`side`, `i`, `j`) and what
/// it's for (`k`), the same every time.
pub(super) fn roll(side: u64, i: i64, j: i64, k: u64) -> f64 {
    let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ (side * 8 + k).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// Where one stone lies: `size` across, stretched by `stretch` on its own
/// axes (quarry stone is blocky and flat, not round), turned `turn` round
/// the slope's up, its middle at `at`, on the slope's `out` (down it),
/// `up` (out of it) and `way` (along the road); its photograph shifted by
/// `shift` copies.
pub(super) struct Laid {
    pub size: f64,
    pub stretch: DVec3,
    pub turn: f64,
    pub at: DVec3,
    pub axes: [DVec3; 3],
    pub shift: [f64; 2],
}

/// Adds stone `shape` laid as `laid` to `body`. Its texture coordinates
/// are projected on to the side of the stone's own box each triangle
/// faces most ([`StoneMesh`]), in units, so the photograph is the same
/// size on every stone.
pub(super) fn add_stone(body: &mut Body, shape: &StoneMesh, laid: &Laid) {
    let StoneMesh { mesh: shape, sides } = shape;
    let [out, up, way] = laid.axes;
    let (sin, cos) = laid.turn.sin_cos();
    // Turned round its up, then laid on the slope's axes.
    let place = |p: DVec3| out * (p.x * cos - p.z * sin) + up * p.y + way * (p.x * sin + p.z * cos);
    let base = body.positions.len() as u32;
    for ((p, n), side) in shape.positions.iter().zip(&shape.normals).zip(sides) {
        let local = DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2]))
            * laid.stretch
            * laid.size;
        let w = laid.at + place(local);
        // A stretched surface's normal is squeezed the other way.
        let n = DVec3::new(f64::from(n[0]), f64::from(n[1]), f64::from(n[2])) / laid.stretch;
        let normal = place(n).normalize_or_zero();
        body.positions.push([w.x as f32, w.y as f32, w.z as f32]);
        body.normals
            .push([normal.x as f32, normal.y as f32, normal.z as f32]);
        let (u, v) = match side {
            1 => (local.x, local.z),
            0 => (local.z, local.y),
            _ => (local.x, local.y),
        };
        body.uvs.push([
            (u / UV_UNITS + laid.shift[0]) as f32,
            (v / UV_UNITS + laid.shift[1]) as f32,
        ]);
    }
    // Axes that turn the stone inside out (one side of the road's are a
    // mirror of the other's) would leave its faces facing in: wind them
    // the other way.
    if out.cross(up).dot(way) < 0.0 {
        body.indices.extend(
            shape
                .indices
                .chunks_exact(3)
                .flat_map(|t| [t[0] + base, t[2] + base, t[1] + base]),
        );
    } else {
        body.indices.extend(shape.indices.iter().map(|&i| i + base));
    }
}

/// A section's stones at each level of detail.
pub(super) type Section = [Body; 3];

/// Lays riprap down each side of the fill `run` (frames along the road,
/// in order) into `out`, and its loose stones, in sections with their own
/// far copies, into `loose`; each side from where it starts sloping past
/// its level `shelf` (units out, right then left), its slope's stones
/// thinned to `density` (1: packed).
pub(super) fn riprap(
    path: &PathSettings,
    shelf: [f64; 2],
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    density: f64,
    out: &mut Vec<Piece>,
    loose: &mut Vec<Copied>,
) {
    let span = f64::from(path.span());
    let edge = f64::from(path.ground_offset(path.span()));
    let run_per_up = f64::from(SKIRT_RUN);
    let mut laid = 0;
    // Sections of stones by side and place along the road.
    let mut sections: Vec<((u64, i64), Section)> = Vec::new();
    for (side, sign) in [1.0, -1.0].into_iter().enumerate() {
        // From where the side starts sloping, past any level shelf.
        let span = shelf[side].max(span);
        let smooth = slope_reach(span, edge, run, ground, sign);
        let mut k = 0;
        while k < run.len() {
            if smooth[k] < SHORTEST {
                k += 1;
                continue;
            }
            let start = k;
            while k < run.len() && smooth[k] >= SHORTEST {
                k += 1;
            }
            if k - start < 2 {
                continue;
            }
            let frames = &run[start..k];
            // The soil at the top, then the bedding in strips to a
            // little past the foot (out from the road's edge).
            for strip in 0..=STRIPS {
                let soil = strip == 0;
                let sections: Vec<Vec<DVec2>> = smooth[start..k]
                    .iter()
                    .map(|&reach| {
                        let bottom = reach + 0.8;
                        let top_of_stone = SOIL.min(bottom * 0.5);
                        let out_at = |strip: usize| match strip {
                            0 => 0.2,
                            s => {
                                top_of_stone
                                    + (bottom - top_of_stone) * (s - 1) as f64 / STRIPS as f64
                            }
                        };
                        let at = |out_by: f64, first: bool| {
                            // From the road's edge, its top kept under it.
                            let x = span + out_by;
                            let y =
                                edge - out_by / run_per_up - if first { ABOVE + 0.1 } else { 0.0 };
                            (x * sign, y)
                        };
                        let (o0, o1) = if soil {
                            (out_at(0), top_of_stone)
                        } else {
                            (out_at(strip), out_at(strip + 1))
                        };
                        let (x0, y0) = at(o0, soil);
                        let (x1, y1) = at(o1, false);
                        // The soil's a little lower than the stone's
                        // bedding, which laps over its edge.
                        let lift = if soil { -0.2 } else { 0.0 };
                        vec![
                            DVec2::new(x0, y0 - UNDER),
                            DVec2::new(x1, y1 - UNDER),
                            DVec2::new(x1, y1 + ABOVE + lift),
                            DVec2::new(x0, y0 + ABOVE + lift),
                        ]
                    })
                    .collect();
                let (name, material, color, rough) = if soil {
                    ("RiprapSoil", Material::Sand, SOIL_COLOR, ROUGH * 0.4)
                } else {
                    ("Riprap", Material::Granite, RIPRAP, ROUGH)
                };
                let mut laid_piece = piece(name, loft(frames, &sections, rough), material, color);
                if !soil {
                    // Gravel showing between the stones, not black.
                    laid_piece.variant = RIPRAP_BEDDING_MATERIAL.to_owned();
                }
                put(out, laid_piece);
            }
            stones(
                span,
                edge,
                sign,
                frames,
                &smooth[start..k],
                density,
                &mut laid,
                &mut sections,
            );
        }
    }
    for ((key, _), [near, middle, far]) in sections {
        if near.indices.is_empty() {
            continue;
        }
        loose.push(Copied {
            piece: Piece {
                collides: false,
                variant: RIPRAP_STONE_TONES[(key % 4) as usize].to_owned(),
                ..piece("RiprapStones", near, Material::Granite, STONES)
            },
            lods: vec![middle, far],
        });
    }
}

/// Which of [`RIPRAP_STONE_TONES`] a stone whose roll is `roll` is drawn
/// in: one in two light grey, three in ten mid grey, one in five brown.
fn tone_of(roll: f64) -> usize {
    if roll < 0.5 {
        0
    } else if roll < 0.8 {
        1
    } else {
        2
    }
}

/// How far out each of `run`'s frames' side `sign` slopes down from
/// `start` units out (`edge` over its line) before it meets the ground, smoothed along the road
/// so what lies on it doesn't jump, and 0 where it's shorter than
/// [`SHORTEST`].
pub(super) fn slope_reach(
    start: f64,
    edge: f64,
    run: &[Frame],
    ground: &impl Fn(DVec2) -> Option<f64>,
    sign: f64,
) -> Vec<f64> {
    let run_per_up = f64::from(SKIRT_RUN);
    let reach: Vec<f64> = run
        .iter()
        .map(|f| {
            let top = f.at.y + edge;
            let mut out_by = 0.0;
            while out_by < f64::from(LONGEST_SKIRT) {
                let slope = top - out_by / run_per_up;
                match ground_beside(ground, f, sign * (start + out_by), 0.0) {
                    Some(g) if g > slope + ON_SLOPE => break,
                    None => break,
                    _ => out_by += 1.0,
                }
            }
            out_by
        })
        .collect();
    (0..reach.len())
        .map(|k| {
            let window = &reach[k.saturating_sub(2)..=(k + 2).min(reach.len() - 1)];
            if reach[k] < SHORTEST {
                0.0
            } else {
                window.iter().sum::<f64>() / window.len() as f64
            }
        })
        .collect()
}

/// Packs stones down the slope beside `frames` (`reach` units out at each
/// before the ground; `edge` the road's edge over its line, `span` out
/// from it, on the side `sign`), from the soil to a row of bigger ones
/// along its foot, into `sections`, while fewer than [`MOST_STONES`] are
/// `laid`; of the slope's (not the foot's), a `density` share.
#[allow(clippy::too_many_arguments)]
fn stones(
    span: f64,
    edge: f64,
    sign: f64,
    frames: &[Frame],
    reach: &[f64],
    density: f64,
    laid: &mut usize,
    sections: &mut Vec<((u64, i64), Section)>,
) {
    let shapes = quarry_shapes();
    if shapes.is_empty() {
        return;
    }
    let run_per_up = f64::from(SKIRT_RUN);
    let fall = (run_per_up * run_per_up + 1.0).sqrt();
    let side = u64::from(sign < 0.0);
    let (first, last) = (frames[0].along, frames[frames.len() - 1].along);
    let mut i = (first / ALONG_STEP).ceil() as i64;
    while (i as f64) * ALONG_STEP < last && *laid < MOST_STONES {
        let along = i as f64 * ALONG_STEP;
        let f = frame_at(frames, along);
        // The reach here, between the frames either side.
        let k = frames
            .iter()
            .position(|g| g.along >= along)
            .unwrap_or(frames.len() - 1);
        let reach = reach[k];
        let outward = f.right * sign;
        let axes = [
            (outward * run_per_up - DVec3::Y) / fall,
            (outward + DVec3::Y * run_per_up) / fall,
            f.way,
        ];
        // Its section by side, tone and place along the road.
        let along_key = (along / SECTION).floor() as i64;
        let section_of = |sections: &mut Vec<((u64, i64), Section)>, tone: f64| {
            let key = (side * 4 + tone_of(tone) as u64, along_key);
            match sections.iter().position(|(have, _)| *have == key) {
                Some(at) => at,
                None => {
                    sections.push((key, Default::default()));
                    sections.len() - 1
                }
            }
        };
        // Stone from the soil's foot (less on a short slope) down.
        let top = SOIL.min(reach * 0.5);
        let rows = ((reach - top) / OUT_STEP).floor().max(0.0) as i64;
        for j in 0..=rows {
            let foot = j == rows;
            // Thinned to `density` by a roll of its own (the same stones
            // stay, whatever the density), but for the row along the foot.
            if !foot && roll(side, i, j, 11) >= density {
                continue;
            }
            let (least, most) = if foot { FOOT_STONES } else { SLOPE_STONES };
            // Graded: two rolls mixed, so more are middling than either
            // end, but not by much.
            let grade = 0.65 * roll(side, i, j, 1) + 0.35 * roll(side, i, j, 6);
            let size = least + (most - least) * grade;
            let out_by = if foot {
                reach - 0.2 * size
            } else {
                top + (j as f64 + 0.5 + (roll(side, i, j, 2) - 0.5) * 0.4) * OUT_STEP
            };
            let stagger = if j % 2 == 1 { 0.5 } else { 0.0 };
            let shift = (stagger + (roll(side, i, j, 3) - 0.5) * 0.3) * ALONG_STEP;
            let surface = f.moved(shift).point(
                sign * (span + out_by.max(0.6)),
                edge - out_by.max(0.6) / run_per_up,
            );
            let shape =
                &shapes[(roll(side, i, j, 4) * shapes.len() as f64) as usize % shapes.len()];
            // On the bedding (over the slope), its middle up by its half
            // height, less what's sunk into it.
            let surface = surface + DVec3::Y * ABOVE;
            // Flattened, and widened along the road (a rock's narrow way)
            // so neighbours touch and pile against each other.
            let stretch = DVec3::new(
                1.0,
                0.75 + 0.25 * roll(side, i, j, 9),
                1.15 + 0.3 * roll(side, i, j, 10),
            );
            let half_up = 0.3 * size * stretch.y / 0.8;
            let stone = Laid {
                size,
                stretch,
                turn: roll(side, i, j, 5) * std::f64::consts::TAU,
                at: surface + axes[1] * half_up * (1.0 - 2.0 * SUNK),
                axes,
                shift: [roll(side, i, j, 7), roll(side, i, j, 8)],
            };
            let at = section_of(sections, roll(side, i, j, 12));
            let section = &mut sections[at].1;
            for (body, level) in section.iter_mut().zip(shape) {
                add_stone(body, level, &stone);
            }
            *laid += 1;
            // Two smaller stones in the gaps between this row and the
            // next, where three stones meet (each other row is shifted
            // half a place, so the gaps are a third and two thirds of
            // the way down, half a place along).
            if foot || j + 1 > rows {
                continue;
            }
            let next_stagger = if j % 2 == 0 { 0.5 } else { 0.0 };
            for (n, (along_by, down_by)) in [(stagger, 1.0 / 3.0), (next_stagger, 2.0 / 3.0)]
                .into_iter()
                .enumerate()
            {
                let k = 20 + 10 * n as u64;
                let (least, most) = FILLERS;
                let size = least + (most - least) * roll(side, i, j, k);
                let out_by = top + (j as f64 + 0.5 + down_by) * OUT_STEP;
                let shift = (along_by + 0.5 + (roll(side, i, j, k + 1) - 0.5) * 0.2) * ALONG_STEP;
                let surface = f.moved(shift).point(
                    sign * (span + out_by.max(0.6)),
                    edge - out_by.max(0.6) / run_per_up,
                ) + DVec3::Y * ABOVE;
                let stretch = DVec3::new(1.0, 0.75 + 0.25 * roll(side, i, j, k + 2), 1.0);
                let half_up = 0.3 * size * stretch.y / 0.8;
                let shape = &shapes
                    [(roll(side, i, j, k + 3) * shapes.len() as f64) as usize % shapes.len()];
                let stone = Laid {
                    size,
                    stretch,
                    turn: roll(side, i, j, k + 4) * std::f64::consts::TAU,
                    at: surface + axes[1] * half_up * (1.0 - 2.0 * SUNK),
                    axes,
                    shift: [roll(side, i, j, k + 5), roll(side, i, j, k + 6)],
                };
                // (simpler shapes, and none far off: they're small and
                // half hidden)
                let at = section_of(sections, roll(side, i, j, 12));
                let section = &mut sections[at].1;
                for (body, level) in section.iter_mut().zip([&shape[1], &shape[2]]) {
                    add_stone(body, level, &stone);
                }
                *laid += 1;
            }
        }
        i += 1;
    }
}
