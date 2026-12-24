//! Quad Remesh: automatic retopology into quads about one size, a face
//! count picked by the creator, lying on the surface it came from.
//!
//! [`quad_remesh`] works in five steps, each on the last one's result:
//!
//! 1. **Fewer triangles**: a mesh with far more than needed is cut down by
//!    meshoptimizer first (its vertices joined across uv seams, so the
//!    surface is one piece), so the next step has less to merge.
//! 2. **Even triangles**: Live detail's split and merge (`live_detail.rs`)
//!    over the whole surface toward edges one length long, the length that
//!    gives the face count asked for, then evened out on the surface.
//! 3. **Pairs**: neighbouring triangles joined into quads, squarest pair
//!    first (corners nearest right angles, faces nearly flat together),
//!    each triangle in one pair at most.
//! 4. **All quads**: every face split as Catmull-Clark splits it, a quad
//!    for each corner (through the face's middle and its edges' middles),
//!    so the pairs' quads become four and a triangle left over three.
//! 5. **On the surface**: each vertex moved halfway to its neighbours'
//!    middle and back onto the first mesh, a few times (`low_poly::relax`).
//!
//! Faces keep their material slots; they come out smooth and without uvs,
//! as Voxel Remesh leaves them. Open borders stay open, and stay put.
//! The edges don't follow the shape's curvature or creases (a direction
//! field, as dedicated retopology tools use, would): they come out even
//! rather than in loops.

use std::collections::HashMap;

use glam::Vec3;

use crate::half_edge::{EditMesh, Polygon};
use crate::live_detail::LiveMesh;
use crate::low_poly::relax;
use crate::reference::Reference;

/// Faces a Quad Remesh makes, at least and at most.
pub const MIN_QUADS: usize = 24;
pub const MAX_QUADS: usize = 200_000;

/// Times the split and merge runs over the surface at most.
const EVEN_PASSES: usize = 12;
/// Corners further than this from a right angle (degrees, summed over
/// the four) don't make a pair, nor two faces bent more than `FOLD` apart.
const SQUARE: f32 = 160.0;
const FOLD: f32 = 0.5;

/// `mesh` rebuilt as about `quads` quads (within [`MIN_QUADS`] and
/// [`MAX_QUADS`]), all four-sided, evenly sized, on its surface.
pub fn quad_remesh(mesh: &EditMesh, quads: usize) -> Result<EditMesh, String> {
    let quads = quads.clamp(MIN_QUADS, MAX_QUADS);
    let (positions, triangles, slots) = joined_triangles(mesh);
    if triangles.is_empty() {
        return Err("There's no surface to remesh".to_owned());
    }
    let area: f32 = triangles
        .iter()
        .map(|t| triangle_area(&positions, *t))
        .sum();
    if area <= 0.0 {
        return Err("There's no surface to remesh".to_owned());
    }
    let reference = Reference::new(mesh);

    // Each pair of triangles ends as four quads: half as many triangles.
    let wanted = (quads / 2).max(MIN_QUADS / 2);
    let length = (4.0 * area / (3.0_f32.sqrt() * wanted as f32)).sqrt();

    // 1. Fewer triangles, when there are far more than needed.
    let (positions, triangles, slots) = if triangles.len() > wanted * 4 {
        fewer(&positions, &triangles, &slots, wanted * 2)
    } else {
        (positions, triangles, slots)
    };

    // 2 to 4, then once more with the length scaled when the count
    // came out far off (pairs not found leave triangles, three quads
    // each, where a pair makes four from two).
    let mut out = quads_at(&positions, &triangles, &slots, &reference, length);
    let off = out.face_count() as f32 / quads as f32;
    if !(0.9..=1.1).contains(&off) {
        out = quads_at(
            &positions,
            &triangles,
            &slots,
            &reference,
            length * off.sqrt(),
        );
    }
    // 5. On the surface.
    relax(&mut out, &reference, 4);
    Ok(out)
}

/// Steps 2 to 4 toward edges `length` long: even triangles, pairs, all
/// quads.
fn quads_at(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    slots: &[u32],
    reference: &Reference,
    length: f32,
) -> EditMesh {
    let count = triangles.len();
    let mut live = LiveMesh::new(
        positions,
        triangles,
        slots.to_vec(),
        vec![0; count],
        vec![false; count],
        &[],
        None,
    );
    let (min, max) = positions
        .iter()
        .fold((positions[0], positions[0]), |(a, b), &p| {
            (a.min(p), b.max(p))
        });
    let middle = (min + max) * 0.5;
    let reach = (max - min).length() + 1.0;
    for _ in 0..EVEN_PASSES {
        if !live.refine(middle, reach, length) {
            break;
        }
    }
    let mut even = live.finish().mesh;
    relax(&mut even, reference, 3);
    split_into_quads(&even, &pairs(&even))
}

/// `mesh`'s triangles over its vertices (one per position: vertices that
/// sit together, as across a seam, joined), and each one's material slot.
#[allow(clippy::type_complexity)]
fn joined_triangles(mesh: &EditMesh) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<u32>) {
    let mut index: HashMap<[u32; 3], u32> = HashMap::new();
    let mut positions = Vec::new();
    let mut vertex = vec![u32::MAX; mesh.vertex_count()];
    for (v, &p) in mesh.positions().iter().enumerate() {
        let key = p.to_array().map(f32::to_bits);
        vertex[v] = *index.entry(key).or_insert_with(|| {
            positions.push(p);
            (positions.len() - 1) as u32
        });
    }
    let mut triangles = Vec::new();
    let mut slots = Vec::new();
    for face in 0..mesh.face_count() as u32 {
        for corners in mesh.triangles(face) {
            let t = corners.map(|e| vertex[mesh.half_edge(e).vertex as usize]);
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                triangles.push(t);
                slots.push(mesh.face(face).material);
            }
        }
    }
    (positions, triangles, slots)
}

fn triangle_area(positions: &[Vec3], [a, b, c]: [u32; 3]) -> f32 {
    let [a, b, c] = [a, b, c].map(|v| positions[v as usize]);
    (b - a).cross(c - a).length() * 0.5
}

/// The triangles cut to about `target` by meshoptimizer, the vertices no
/// triangle uses left out.
#[allow(clippy::type_complexity)]
fn fewer(
    positions: &[Vec3],
    triangles: &[[u32; 3]],
    slots: &[u32],
    target: usize,
) -> (Vec<Vec3>, Vec<[u32; 3]>, Vec<u32>) {
    let indices: Vec<u32> = triangles.iter().flatten().copied().collect();
    let points: Vec<[f32; 3]> = positions.iter().map(|p| p.to_array()).collect();
    let simplified = meshopt::simplify_decoder(
        &indices,
        &points,
        target * 3,
        1.0,
        meshopt::SimplifyOptions::None,
        None,
    );
    // Each kept triangle's slot: the slot of a first-mesh triangle at its
    // first corner.
    let mut slot_at = vec![0; positions.len()];
    for (t, corners) in triangles.iter().enumerate() {
        for &v in corners {
            slot_at[v as usize] = slots[t];
        }
    }
    let mut index = vec![u32::MAX; positions.len()];
    let mut kept = Vec::new();
    let mut out = Vec::new();
    let mut out_slots = Vec::new();
    for corners in simplified.chunks_exact(3) {
        out_slots.push(slot_at[corners[0] as usize]);
        out.push([corners[0], corners[1], corners[2]].map(|v| {
            if index[v as usize] == u32::MAX {
                index[v as usize] = kept.len() as u32;
                kept.push(positions[v as usize]);
            }
            index[v as usize]
        }));
    }
    (kept, out, out_slots)
}

/// The faces to make from `mesh`'s triangles: pairs joined into quads
/// (corners in order, counter-clockwise), and triangles left on their own,
/// each with its slot.
fn pairs(mesh: &EditMesh) -> Vec<(Vec<u32>, u32)> {
    let faces = mesh.face_count();
    let corners: Vec<Vec<u32>> = (0..faces as u32).map(|f| mesh.face_vertices(f)).collect();
    // Each candidate: how far from square, the two triangles, the quad.
    let mut candidates: Vec<(f32, u32, u32, [u32; 4])> = Vec::new();
    for (index, half) in mesh.half_edges().iter().enumerate() {
        let Some(twin) = half.twin else {
            continue;
        };
        let (f, g) = (half.face, mesh.half_edge(twin).face);
        if f >= g || corners[f as usize].len() != 3 || corners[g as usize].len() != 3 {
            continue;
        }
        // Triangle f is a → b → c with this edge a → b; g runs b → a → d.
        let (a, b) = mesh.ends(index as u32);
        let c = mesh.half_edge(mesh.half_edge(half.next).next).vertex;
        let d = mesh
            .half_edge(mesh.half_edge(mesh.half_edge(twin).next).next)
            .vertex;
        let quad = [a, d, b, c];
        let fold = mesh.face_normal(f).dot(mesh.face_normal(g));
        if fold < FOLD {
            continue;
        }
        let points = quad.map(|v| mesh.position(v));
        let mut off = 0.0;
        let mut convex = true;
        for k in 0..4 {
            let here = points[k];
            let to_next = (points[(k + 1) % 4] - here).normalize_or_zero();
            let to_last = (points[(k + 3) % 4] - here).normalize_or_zero();
            let angle = to_next.dot(to_last).clamp(-1.0, 1.0).acos().to_degrees();
            convex &= angle < 175.0;
            off += (angle - 90.0).abs();
        }
        if convex && off < SQUARE {
            candidates.push((off + (1.0 - fold) * 90.0, f, g, quad));
        }
    }
    candidates.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)).then(x.2.cmp(&y.2)));
    let mut used = vec![false; faces];
    let mut out = Vec::with_capacity(faces / 2 + 1);
    for (_, f, g, quad) in candidates {
        if used[f as usize] || used[g as usize] {
            continue;
        }
        used[f as usize] = true;
        used[g as usize] = true;
        out.push((quad.to_vec(), mesh.face(f).material));
    }
    for f in 0..faces {
        if !used[f] {
            out.push((corners[f].clone(), mesh.face(f as u32).material));
        }
    }
    out
}

/// `faces` (over `mesh`'s vertices) each split into a quad per corner,
/// through its middle and its edges' middles, which neighbours share.
fn split_into_quads(mesh: &EditMesh, faces: &[(Vec<u32>, u32)]) -> EditMesh {
    let mut positions = mesh.positions().to_vec();
    let mut middles: HashMap<(u32, u32), u32> = HashMap::new();
    let mut middle_of = |a: u32, b: u32, positions: &mut Vec<Vec3>| {
        let key = (a.min(b), a.max(b));
        *middles.entry(key).or_insert_with(|| {
            positions.push((positions[a as usize] + positions[b as usize]) * 0.5);
            (positions.len() - 1) as u32
        })
    };
    let mut polygons = Vec::with_capacity(faces.len() * 4);
    for (corners, material) in faces {
        let n = corners.len();
        let center = corners.iter().map(|&c| positions[c as usize]).sum::<Vec3>() / n as f32;
        positions.push(center);
        let center = (positions.len() - 1) as u32;
        let edges: Vec<u32> = (0..n)
            .map(|k| middle_of(corners[k], corners[(k + 1) % n], &mut positions))
            .collect();
        for k in 0..n {
            polygons.push(Polygon {
                corners: vec![corners[k], edges[k], center, edges[(k + n - 1) % n]],
                material: *material,
                smooth: true,
                ..Polygon::default()
            });
        }
    }
    EditMesh::new(positions, &polygons)
}
