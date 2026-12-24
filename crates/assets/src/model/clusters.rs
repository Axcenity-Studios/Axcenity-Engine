//! Virtualized geometry's clusters (VG1): each big solid primitive cut
//! into clusters of up to [`MAX_CLUSTER_TRIANGLES`] triangles, with
//! simpler clusters made from groups of them, kept in
//! [`Primitive::clusters`] so the renderer can draw every part of the mesh
//! at the detail its size on screen needs (the data and how a view picks
//! from it: `axcenity_render_types::clusters`).
//!
//! Built with meshoptimizer's cluster LOD code (`clusterlod.h`, MIT, by
//! Arseny Kapoulkine, vendored by the `meshopt` crate this crate already
//! simplifies with), which follows the Nanite talk (Brian Karis, "Nanite:
//! A Deep Dive", SIGGRAPH 2021). Normals and texture coordinates count
//! against moving corners as they do for the plain levels of detail
//! (`lod.rs`), and seams in either are kept.
//!
//! Which primitives get clusters ([`wanted`]): solid and cut-out ones of
//! at least [`MIN_TRIANGLES`]. A cut-out's (leaves, a fence: CA3) are
//! built keeping its outline ([`build_keeping_outline`]): no corner on an
//! open edge moves, so no leaf shrinks or vanishes in a simpler level, and
//! only the corners inside a leaf go; one whose levels can't come down to
//! [`CUT_OUT_SAVING`] of its triangles keeps the plain levels of detail (a plant of flat cards, which has
//! no corners inside a leaf). Left to the plain levels of detail too:
//! see-through ones (drawn back to front, not by depth), and animated ones
//! (skinned or with blend shapes: a cut made at rest may move the surface
//! where the pose bends it). A project's model keeps its clusters on disk
//! (`cluster_cache.rs`) and in its cooked copy, so they're built once.
//! `AXCENITY_NO_VIRTUAL_GEOMETRY` turns building them off.

use std::sync::Arc;

use axcenity_render_types::clusters::{ClusterMesh, MAX_CLUSTER_TRIANGLES};
// Only the builder, which a web page doesn't have, makes these.
#[cfg(not(target_arch = "wasm32"))]
use axcenity_render_types::clusters::{Cluster, ClusterGroup, ClusterNode, ErrorSphere, ORIGINAL};

use super::{AlphaMode, InProject, Primitive, cluster_cache};
use crate::cooked::ContentHasher;

/// Primitives with fewer triangles than this keep only their plain levels
/// of detail. Measured on the owner's desktop (2026-12-22): at 2,048,
/// Desert Homestead's 598 mid-sized items drew as clusters and the frame
/// fell from 170 to 160 frames a second (choosing their cuts on the CPU
/// cost more than the triangles saved); at 16,384 only 11 did and it drew
/// at 173, while a field of 250,000-triangle rocks kept its gain (95 to
/// 425). See `docs/rendering/virtual-geometry.md`.
pub(super) const MIN_TRIANGLES: usize = 16_384;

/// The lowest `AXCENITY_CLUSTER_MIN_TRIANGLES` takes: sixteen clusters or
/// fewer gain little from choosing among them.
const LOWEST_MIN_TRIANGLES: usize = 2048;

/// The fewest triangles a primitive gets clusters with: [`MIN_TRIANGLES`],
/// or `AXCENITY_CLUSTER_MIN_TRIANGLES` (2,048 at least), to measure where
/// clusters start to pay.
pub(super) fn min_triangles() -> usize {
    static MIN: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *MIN.get_or_init(|| {
        std::env::var("AXCENITY_CLUSTER_MIN_TRIANGLES")
            .ok()
            .and_then(|value| value.trim().parse::<usize>().ok())
            .map_or(MIN_TRIANGLES, |value| value.max(LOWEST_MIN_TRIANGLES))
    })
}

/// The share of a cut-out's triangles its simplest levels must come down
/// to for it to get clusters ([`build_keeping_outline`]). A leaf of 4 × 4
/// squares keeps its outline's 16 corners, so it comes down to about half.
const CUT_OUT_SAVING: f32 = 0.6;

/// How many children a node of the tree over the groups has at most.
const NODE_WIDTH: usize = 8;

/// How much normals and texture coordinates count against moving corners
/// (as `lod.rs` weighs them).
const NORMAL_WEIGHT: f32 = 0.5;
const UV_WEIGHT: f32 = 1.0;

/// Whether clusters are built: unless `AXCENITY_NO_VIRTUAL_GEOMETRY` is set.
pub(crate) fn on() -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    !*OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_VIRTUAL_GEOMETRY").is_some())
}

/// Whether `primitive` is drawn by its clusters (see the module's notes).
pub(super) fn wanted(primitive: &Primitive) -> bool {
    primitive.indices.len() / 3 >= min_triangles()
        && primitive.indices.len().is_multiple_of(3)
        && matches!(
            primitive.material.alpha_mode,
            AlphaMode::Opaque | AlphaMode::Mask { .. }
        )
        && primitive.joints.is_empty()
        && primitive.morphs.is_empty()
        && u32::try_from(primitive.positions.len()).is_ok()
        && primitive
            .indices
            .iter()
            .all(|&index| (index as usize) < primitive.positions.len())
}

/// Gives each of `primitives` that's [`wanted`] its clusters: from the
/// cache for a model `in_project` that has them there, else built (and
/// kept there). The primitives must be fitted already.
pub(super) fn attach(primitives: &mut [Primitive], in_project: Option<InProject<'_>>) {
    if !on() {
        return;
    }
    let chosen: Vec<usize> = (0..primitives.len())
        .filter(|&index| wanted(&primitives[index]))
        .collect();
    if chosen.is_empty() {
        return;
    }
    let cache = in_project.map(|at| (at, key(chosen.iter().map(|&index| &primitives[index]))));
    let corners: Vec<usize> = chosen
        .iter()
        .map(|&index| primitives[index].positions.len())
        .collect();
    let meshes = match cache.and_then(|(at, key)| cluster_cache::read(at, key, &corners)) {
        Some(meshes) => meshes,
        None => {
            let meshes: Vec<Option<ClusterMesh>> = chosen
                .iter()
                .map(|&index| {
                    let primitive = &primitives[index];
                    let build = if is_cut_out(primitive) {
                        build_keeping_outline
                    } else {
                        build
                    };
                    build(
                        &primitive.positions,
                        &primitive.normals,
                        &primitive.uvs,
                        &primitive.indices,
                    )
                })
                .collect();
            if let Some((at, key)) = cache {
                cluster_cache::write(at, key, &meshes);
            }
            meshes
        }
    };
    for (index, mesh) in chosen.into_iter().zip(meshes) {
        let primitive = &mut primitives[index];
        primitive.clusters = mesh.map(Arc::new);
        // `lod.rs` left its copies to its clusters, unless the file has
        // its own (VG6).
        // A cut-out without clusters isn't simplified (`lod.rs`).
        if primitive.lods.is_empty() {
            if primitive.clusters.is_some() {
                super::lod::copies_from_clusters(primitive);
            } else if !is_cut_out(primitive) {
                super::lod::simplify_copies(primitive);
            }
        }
    }
}

fn is_cut_out(primitive: &Primitive) -> bool {
    matches!(primitive.material.alpha_mode, AlphaMode::Mask { .. })
}

/// What a primitive's clusters depend on: the settings here, whether it's
/// a cut-out, and its corners, normals, texture coordinates and triangles.
fn key<'a>(primitives: impl Iterator<Item = &'a Primitive>) -> u64 {
    // Bump to make every cached cluster mesh stale when building changes
    // in a way the settings below don't show.
    const VERSION: u32 = 1;
    let mut hasher = ContentHasher::new(u64::from(VERSION));
    hasher.pair(MAX_CLUSTER_TRIANGLES, NODE_WIDTH as u32);
    hasher.pair(NORMAL_WEIGHT.to_bits(), UV_WEIGHT.to_bits());
    for primitive in primitives {
        hasher.pair(
            primitive.positions.len() as u32,
            primitive.indices.len() as u32,
        );
        hasher.pair(primitive.normals.len() as u32, primitive.uvs.len() as u32);
        // Solid ones' keys are as they were before cut-outs had clusters.
        if is_cut_out(primitive) {
            hasher.pair(u32::MAX, 1);
        }
        let mut floats = primitive
            .positions
            .iter()
            .chain(&primitive.normals)
            .flatten()
            .chain(primitive.uvs.iter().flatten())
            .map(|value| value.to_bits());
        while let Some(low) = floats.next() {
            hasher.pair(low, floats.next().unwrap_or(0));
        }
        // Triangles in any order make the same clusters' triangles, but
        // not the same clusters: the order counts.
        for pair in primitive.indices.chunks(2) {
            hasher.pair(pair[0], pair.get(1).copied().unwrap_or(0));
        }
    }
    hasher.finish()
}

/// The clusters of the mesh `positions` and `indices` (three a triangle),
/// with `normals` and `uvs` (one per position, or empty) weighed against
/// moving corners. `None` for a mesh with nothing to cut (no triangles,
/// an index past the corners).
///
/// In a web page (wasm32) always `None`: the `meshopt` crate builds
/// meshoptimizer's cluster code only where it has a C++ standard library,
/// so the web player draws every mesh whole.
pub fn build(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Option<ClusterMesh> {
    build_with(positions, normals, uvs, indices, false)
}

/// [`build`] for a cut-out: corners on open edges (a leaf's outline) are
/// locked and nothing is simplified past what they allow, so every leaf
/// keeps its outline at every level. `None` too if its simplest levels
/// can't come down to [`CUT_OUT_SAVING`] of its triangles (flat cards
/// have only outline corners), as clusters wouldn't pay then.
pub fn build_keeping_outline(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
) -> Option<ClusterMesh> {
    let mesh = build_with(positions, normals, uvs, indices, true)?;
    let most = (indices.len() / 3) as f32 * CUT_OUT_SAVING;
    mesh.cut_to(most as u32).is_some().then_some(mesh)
}

#[cfg(target_arch = "wasm32")]
fn build_with(
    _positions: &[[f32; 3]],
    _normals: &[[f32; 3]],
    _uvs: &[[f32; 2]],
    _indices: &[u32],
    _keep_outline: bool,
) -> Option<ClusterMesh> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn build_with(
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
    uvs: &[[f32; 2]],
    indices: &[u32],
    keep_outline: bool,
) -> Option<ClusterMesh> {
    let count = positions.len();
    let vertex_count = u32::try_from(count).ok()?;
    if indices.is_empty()
        || !indices.len().is_multiple_of(3)
        || indices.iter().any(|&index| index >= vertex_count)
    {
        return None;
    }
    let bytes: Vec<u8> = positions
        .iter()
        .flatten()
        .flat_map(|value| value.to_ne_bytes())
        .collect();
    let vertices = meshopt::VertexDataAdapter::new(&bytes, 12, 0).ok()?;
    let has_normals = normals.len() == count;
    let has_uvs = uvs.len() == count;
    let stride = 3 * usize::from(has_normals) + 2 * usize::from(has_uvs);
    let mut attributes = Vec::with_capacity(count * stride);
    for vertex in 0..count {
        if has_normals {
            attributes.extend(normals[vertex]);
        }
        if has_uvs {
            attributes.extend(uvs[vertex]);
        }
    }
    let mut weights = Vec::new();
    if has_normals {
        weights.extend([NORMAL_WEIGHT; 3]);
    }
    if has_uvs {
        weights.extend([UV_WEIGHT; 2]);
    }
    let locks = keep_outline.then(|| outline_locks(positions, indices));
    let mut mesh = meshopt::ClodMesh::new(indices, &vertices);
    mesh.vertex_lock = locks.as_deref();
    if stride > 0 {
        mesh.vertex_attributes = &attributes;
        mesh.vertex_attributes_stride = stride * size_of::<f32>();
        mesh.attribute_weights = &weights;
        // Seams in normals (creases) and texture coordinates stay where they are.
        mesh.attribute_protect_mask = (1 << stride) - 1;
    }
    let mut config = meshopt::clod_default_config(MAX_CLUSTER_TRIANGLES as usize);
    // Each cluster's own sphere, for culling it.
    config.optimize_bounds = true;
    if keep_outline {
        // Permissive and sloppy simplifying drop whole leaves, locked
        // corners or not (measured: 40,000 card triangles came out as 43).
        config.simplify_permissive = false;
        config.simplify_fallback_permissive = false;
        config.simplify_fallback_sloppy = false;
    }

    let mut out = ClusterMesh {
        vertex_count,
        ..ClusterMesh::default()
    };
    let mut groups = Vec::new();
    meshopt::clod_build(config, &mesh, |group, clusters| {
        let id = out.groups.len() as u32;
        out.groups.push(ClusterGroup {
            depth: group.depth.max(0) as u32,
            simplified: sphere(&group.simplified),
        });
        groups.push(group);
        for cluster in clusters {
            out.clusters.push(Cluster {
                first_index: out.indices.len() as u32,
                triangle_count: (cluster.indices.len() / 3) as u32,
                vertex_count: cluster.vertex_count as u32,
                group: id,
                refined: u32::try_from(cluster.refined).unwrap_or(ORIGINAL),
                bounds: [
                    cluster.bounds.center[0],
                    cluster.bounds.center[1],
                    cluster.bounds.center[2],
                    cluster.bounds.radius,
                ],
            });
            out.indices.extend_from_slice(cluster.indices);
        }
        id as i32
    });
    out.levels = out.groups.iter().map(|group| group.depth + 1).max()?;
    out.nodes = meshopt::clod_build_hierarchy(&groups, NODE_WIDTH, out.levels as usize)
        .iter()
        .map(|node| ClusterNode {
            bounds: sphere(&node.bounds),
            group: u32::try_from(node.group).unwrap_or(ORIGINAL),
            first_child: node.child_offset,
            child_count: node.child_count,
        })
        .collect();
    out.is_whole().then_some(out)
}

/// For each corner, locked if it's on an open edge (one only one triangle
/// has), corners at the same place counted as one (a seam in texture
/// coordinates isn't an edge).
#[cfg(not(target_arch = "wasm32"))]
fn outline_locks(positions: &[[f32; 3]], indices: &[u32]) -> Vec<meshopt::SimplifyVertex> {
    use std::collections::HashMap;
    let mut places: HashMap<[u32; 3], u32> = HashMap::new();
    let place: Vec<u32> = positions
        .iter()
        .map(|position| {
            let next = places.len() as u32;
            *places.entry(position.map(f32::to_bits)).or_insert(next)
        })
        .collect();
    let mut edges: HashMap<(u32, u32), u32> = HashMap::new();
    for triangle in indices.chunks_exact(3) {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (place[triangle[a] as usize], place[triangle[b] as usize]);
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let mut open = vec![false; places.len()];
    for ((a, b), count) in edges {
        if count == 1 {
            open[a as usize] = true;
            open[b as usize] = true;
        }
    }
    place
        .iter()
        .map(|&place| {
            if open[place as usize] {
                meshopt::SimplifyVertex::Lock
            } else {
                meshopt::SimplifyVertex::None
            }
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn sphere(bounds: &meshopt::ClodBounds) -> ErrorSphere {
    ErrorSphere {
        center: bounds.center,
        radius: bounds.radius,
        error: bounds.error,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use axcenity_render_types::clusters::{CutProjection, CutView};
    use glam::{Mat4, Vec3};

    use super::*;

    /// Positions, normals, texture coordinates and triangles.
    type Mesh = (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>);

    /// `leaves` flat square leaves scattered in a box, each a grid of
    /// `cells` × `cells` squares (1 is a plain card).
    fn leaves(leaves: u32, cells: u32) -> Mesh {
        let (mut positions, mut normals, mut uvs, mut indices) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for leaf in 0..leaves {
            let at = |k: f32| ((leaf as f32 + 1.0) * k).fract();
            let (x, y, z) = (at(0.618), at(0.755), at(0.570));
            let first = positions.len() as u32;
            for row in 0..=cells {
                for column in 0..=cells {
                    let (u, v) = (column as f32 / cells as f32, row as f32 / cells as f32);
                    positions.push([x + u * 0.05, y + v * 0.05, z]);
                    normals.push([0.0, 0.0, 1.0]);
                    uvs.push([u, v]);
                }
            }
            for row in 0..cells {
                for column in 0..cells {
                    let a = first + row * (cells + 1) + column;
                    let below = a + cells + 1;
                    indices.extend([a, a + 1, below + 1, a, below + 1, below]);
                }
            }
        }
        (positions, normals, uvs, indices)
    }

    fn area(positions: &[[f32; 3]], indices: &[u32]) -> f32 {
        indices
            .chunks_exact(3)
            .map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(positions[i as usize]));
                (b - a).cross(c - a).length() / 2.0
            })
            .sum()
    }

    /// A cut-out's simpler levels keep every leaf whole: corners inside a
    /// leaf go, its outline stays. Built as a solid one, leaves vanish.
    #[test]
    fn a_cut_outs_levels_keep_every_leaf_whole() {
        let (positions, normals, uvs, indices) = leaves(2500, 4);
        let full = area(&positions, &indices);
        let mesh = build_keeping_outline(&positions, &normals, &uvs, &indices).unwrap();
        let most = (indices.len() / 3) as f32 * CUT_OUT_SAVING;
        let triangles = mesh.triangles_of(&mesh.cut_to(most as u32).unwrap());
        assert!(
            triangles.len() / 3 <= most as usize,
            "{}",
            triangles.len() / 3
        );
        let kept = area(&positions, &triangles);
        assert!((kept - full).abs() < full * 1e-3, "{kept} of {full}");
        let solid = build(&positions, &normals, &uvs, &indices).unwrap();
        let smaller = solid.triangles_of(&solid.cut_to(1000).unwrap());
        assert!(area(&positions, &smaller) < full / 2.0);
    }

    /// Flat cards have no corners inside a leaf, so keeping their outline
    /// leaves nothing to take away: they get no clusters.
    #[test]
    fn a_cut_out_of_flat_cards_gets_no_clusters() {
        let (positions, normals, uvs, indices) = leaves(20_000, 1);
        assert!(build_keeping_outline(&positions, &normals, &uvs, &indices).is_none());
        let mut cards = Primitive::new(positions, normals, uvs, indices, Default::default());
        cards.material.alpha_mode = AlphaMode::Mask { cutoff: 0.5 };
        let mut primitives = [cards];
        attach(&mut primitives, None);
        assert!(primitives[0].clusters.is_none());
        assert!(primitives[0].lods.is_empty(), "a cut-out isn't simplified");
    }

    /// A closed sphere of `rings` rings, every corner shared by its
    /// triangles (texture coordinates by angle, so it has a seam).
    fn sphere_mesh(rings: u32) -> Mesh {
        let segments = rings * 2;
        let (mut positions, mut normals, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
        for ring in 0..=rings {
            let down = std::f32::consts::PI * ring as f32 / rings as f32;
            for segment in 0..=segments {
                // The seam's last column at the first's place exactly, and
                // each pole one point, so neighbours share positions.
                let around = std::f32::consts::TAU * (segment % segments) as f32 / segments as f32;
                let normal = if ring == 0 || ring == rings {
                    Vec3::Y * down.cos().signum()
                } else {
                    Vec3::new(
                        down.sin() * around.cos(),
                        down.cos(),
                        down.sin() * around.sin(),
                    )
                };
                positions.push((normal * 0.5).to_array());
                normals.push(normal.to_array());
                uvs.push([segment as f32 / segments as f32, ring as f32 / rings as f32]);
            }
        }
        let row = segments + 1;
        let mut indices = Vec::new();
        for ring in 0..rings {
            for segment in 0..segments {
                let a = ring * row + segment;
                let (b, c, d) = (a + 1, a + row, a + row + 1);
                if ring > 0 {
                    indices.extend([a, b, c]);
                }
                if ring + 1 < rings {
                    indices.extend([b, d, c]);
                }
            }
        }
        (positions, normals, uvs, indices)
    }

    /// A flat grid of `size` × `size` squares from 0 to `size` on X and Z.
    fn grid(size: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let mut positions = Vec::new();
        for z in 0..=size {
            for x in 0..=size {
                let bump = ((x as f32 * 0.7).sin() * (z as f32 * 0.4).cos()) * 0.2;
                positions.push([x as f32, bump, z as f32]);
            }
        }
        let row = size + 1;
        let mut indices = Vec::new();
        for z in 0..size {
            for x in 0..size {
                let a = z * row + x;
                indices.extend([a, a + row, a + 1, a + 1, a + row, a + row + 1]);
            }
        }
        (positions, indices)
    }

    /// Each edge of `indices` by the positions of its ends (so a seam's
    /// two corners at one place are one end), and how many triangles
    /// share it.
    fn edges(positions: &[[f32; 3]], indices: &[u32]) -> HashMap<([u32; 3], [u32; 3]), u32> {
        let at = |index: u32| positions[index as usize].map(f32::to_bits);
        let mut edges = HashMap::new();
        for triangle in indices.chunks(3) {
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (at(triangle[a]), at(triangle[b]));
                *edges
                    .entry(if a < b { (a, b) } else { (b, a) })
                    .or_insert(0) += 1;
            }
        }
        edges
    }

    fn view(eye: Vec3) -> CutView {
        CutView {
            eye,
            projection: CutProjection::Perspective {
                cot_half_fov: 1.0,
                near: 0.01,
            },
            height_pixels: 1080.0,
            max_error_pixels: 1.0,
        }
    }

    #[test]
    fn a_sphere_cut_from_any_distance_stays_closed() {
        let (positions, normals, uvs, indices) = sphere_mesh(64);
        let mesh = build(&positions, &normals, &uvs, &indices).expect("clusters");
        assert!(mesh.levels > 2, "{} levels", mesh.levels);
        assert_eq!(mesh.source_triangles() as usize, indices.len() / 3);
        assert!(
            mesh.clusters
                .iter()
                .all(|c| c.triangle_count <= MAX_CLUSTER_TRIANGLES)
        );
        let mut drawn = Vec::new();
        for distance in [0.6, 1.0, 3.0, 10.0, 40.0, 200.0, 5000.0] {
            let cut = mesh.cut(&view(Vec3::new(0.0, 0.0, distance)), &Mat4::IDENTITY);
            let triangles = mesh.triangles_of(&cut);
            // Every edge shared by exactly two triangles: no crack, no
            // part drawn twice.
            let open = edges(&positions, &triangles)
                .into_iter()
                .filter(|&(_, count)| count != 2)
                .count();
            assert_eq!(open, 0, "{open} open edges at {distance}");
            drawn.push(triangles.len() / 3);
        }
        // Fewer triangles the farther away, down to the simplest level.
        assert!(drawn.windows(2).all(|pair| pair[0] >= pair[1]), "{drawn:?}");
        // Its near side at full detail (its far side, twice as far, may
        // be simpler already).
        assert!(drawn[0] * 10 > indices.len() / 3 * 9, "{drawn:?}");
        assert!(drawn[drawn.len() - 1] * 20 < drawn[0], "{drawn:?}");
    }

    #[test]
    fn a_spheres_page_cut_from_any_distance_stays_closed() {
        let (positions, normals, uvs, indices) = sphere_mesh(64);
        let mesh = build(&positions, &normals, &uvs, &indices).expect("clusters");
        let depth = mesh.resident_depth().expect("levels enough to keep a page");
        let (page, corners) = mesh.page(depth);
        assert!(page.is_whole());
        // A quarter of the full mesh's triangles at most, and fewer corners.
        assert!(
            page.indices.len() * 4 <= indices.len(),
            "{}",
            page.indices.len()
        );
        assert!(corners.len() < positions.len());
        let ranges = page.group_ranges().expect("groups together");
        let mut wanted_finer = Vec::new();
        for distance in [0.6, 3.0, 40.0, 5000.0] {
            let mut cut = Vec::new();
            let held = page.cut_in_view_down_to(
                &ranges,
                (&view(Vec3::new(0.0, 0.0, distance)), &Mat4::IDENTITY),
                |_, _| true,
                depth,
                &mut cut,
            );
            wanted_finer.push(held);
            let triangles: Vec<u32> = page
                .triangles_of(&cut)
                .iter()
                .map(|&corner| corners[corner as usize])
                .collect();
            let open = edges(&positions, &triangles)
                .into_iter()
                .filter(|&(_, count)| count != 2)
                .count();
            assert_eq!(open, 0, "{open} open edges at {distance}");
        }
        // Up close it wants the full mesh; far away the page is enough.
        assert_eq!(wanted_finer.first(), Some(&true));
        assert_eq!(wanted_finer.last(), Some(&false));
    }

    /// What ray traced and software GI need of a simpler copy (VG6): the
    /// copies from cuts are closed, each edge met once each way (wound
    /// alike), facing out (counter-clockwise seen from outside), and near
    /// the share of triangles simplifying aims for.
    #[test]
    fn a_clustered_primitives_copies_are_closed_cuts_wound_outward() {
        let (positions, normals, uvs, indices) = sphere_mesh(128);
        let triangles = indices.len() / 3;
        let material = super::super::ModelMaterial::default();
        let mut made = vec![Primitive::new(positions, normals, uvs, indices, material)];
        attach(&mut made, None);
        let primitive = &made[0];
        assert!(primitive.clusters.is_some());
        assert_eq!(primitive.lods.len(), 2, "two copies");
        for (copy, target) in primitive.lods.iter().zip([0.5, 0.25]) {
            let kept = copy.indices.len() / 3;
            let aim = (triangles as f32 * target) as usize;
            assert!(kept <= aim && kept * 10 >= aim * 6, "{kept} for {aim}");
            let at = |index: u32| copy.positions[index as usize].map(f32::to_bits);
            let mut directed: HashMap<([u32; 3], [u32; 3]), u32> = HashMap::new();
            let mut volume = 0.0;
            for triangle in copy.indices.chunks(3) {
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    *directed
                        .entry((at(triangle[a]), at(triangle[b])))
                        .or_insert(0) += 1;
                }
                let [a, b, c] =
                    [0, 1, 2].map(|corner| Vec3::from(copy.positions[triangle[corner] as usize]));
                volume += a.dot(b.cross(c)) / 6.0;
            }
            let unmatched = directed
                .iter()
                .filter(|&(&(a, b), &count)| count != 1 || directed.get(&(b, a)) != Some(&1))
                .count();
            assert_eq!(unmatched, 0, "{unmatched} edges not met once each way");
            // A sphere of radius 0.5 holds about 0.52.
            assert!(volume > 0.45, "facing out: {volume}");
        }
    }

    #[test]
    fn a_grid_seen_along_its_length_mixes_levels_without_cracks() {
        let (positions, indices) = grid(160);
        let mesh = build(&positions, &[], &[], &indices).expect("clusters");
        let full_edges = edges(&positions, &indices);
        let outline = |edges: &HashMap<_, u32>| {
            let mut ends: Vec<_> = edges
                .iter()
                .filter(|&(_, &count)| count == 1)
                .flat_map(|(&(a, b), _)| [a, b])
                .collect();
            ends.sort_unstable();
            ends.dedup();
            ends
        };
        let full_outline_length: f32 = full_edges
            .iter()
            .filter(|&(_, &count)| count == 1)
            .map(|(&(a, b), _)| {
                Vec3::from(a.map(f32::from_bits)).distance(Vec3::from(b.map(f32::from_bits)))
            })
            .sum();
        // Low over one corner, looking across: near squares need the full
        // mesh, far ones much less.
        let eye = Vec3::new(-2.0, 3.0, -2.0);
        let cut = mesh.cut(&view(eye), &Mat4::IDENTITY);
        let depths: std::collections::BTreeSet<u32> = cut
            .iter()
            .map(|&index| {
                let cluster = mesh.clusters[index as usize];
                cluster
                    .refined()
                    .map_or(0, |group| mesh.groups[group as usize].depth + 1)
            })
            .collect();
        assert!(depths.len() > 2, "levels drawn: {depths:?}");
        let triangles = mesh.triangles_of(&cut);
        let cut_edges = edges(&positions, &triangles);
        // Inside, every edge has two triangles; the outer edge only one,
        // and it's the grid's own outline (it may lose corners along it,
        // never move off it).
        assert!(cut_edges.values().all(|&count| count <= 2));
        let full_ends = outline(&full_edges);
        assert!(
            outline(&cut_edges)
                .iter()
                .all(|end| full_ends.binary_search(end).is_ok())
        );
        let cut_outline_length: f32 = cut_edges
            .iter()
            .filter(|&(_, &count)| count == 1)
            .map(|(&(a, b), _)| {
                Vec3::from(a.map(f32::from_bits)).distance(Vec3::from(b.map(f32::from_bits)))
            })
            .sum();
        assert!(
            (cut_outline_length - full_outline_length).abs() < 0.5,
            "outline {cut_outline_length} of {full_outline_length}"
        );
        assert!(triangles.len() < indices.len() / 2);
        assert_eq!(mesh.cut_by_tree(&view(eye), &Mat4::IDENTITY), cut);
    }

    #[test]
    fn walking_the_tree_finds_what_checking_every_cluster_does() {
        let (positions, normals, uvs, indices) = sphere_mesh(96);
        let mesh = build(&positions, &normals, &uvs, &indices).expect("clusters");
        let placed = Mat4::from_scale_rotation_translation(
            Vec3::splat(4.0),
            glam::Quat::from_rotation_y(0.7),
            Vec3::new(3.0, 0.0, -1.0),
        );
        let ranges = mesh.group_ranges().expect("each group's clusters together");
        for distance in [2.5, 6.0, 20.0, 80.0, 400.0] {
            let view = view(Vec3::new(distance, 1.0, 0.0));
            let cut = mesh.cut(&view, &placed);
            assert_eq!(mesh.cut_by_tree(&view, &placed), cut);
            let mut found = Vec::new();
            mesh.cut_in_view(&ranges, &view, &placed, |_, _| true, &mut found);
            found.sort_unstable();
            assert_eq!(found, cut);
            // Seeing only the world past x = 4.5 (the sphere spans 1 to 5)
            // keeps only clusters that reach it.
            let mut half = Vec::new();
            mesh.cut_in_view(
                &ranges,
                &view,
                &placed,
                |center, radius| center.x + radius >= 4.5,
                &mut half,
            );
            // Near enough for many clusters, some are left out.
            if cut.len() > 20 {
                assert!(half.len() < cut.len(), "{} of {}", half.len(), cut.len());
            }
            assert!(!half.is_empty());
            assert!(half.iter().all(|index| cut.binary_search(index).is_ok()));
        }
    }

    #[test]
    fn cluster_bytes_read_back() {
        let (positions, normals, uvs, indices) = sphere_mesh(48);
        let mesh = build(&positions, &normals, &uvs, &indices).expect("clusters");
        assert_eq!(ClusterMesh::from_bytes(&mesh.to_bytes()), Some(mesh));
    }

    #[test]
    fn small_see_through_or_animated_primitives_get_none() {
        let (positions, normals, uvs, indices) = sphere_mesh(128);
        let mut primitive = Primitive::new(
            positions,
            normals,
            uvs,
            indices,
            super::super::ModelMaterial::default(),
        );
        assert!(wanted(&primitive));
        // A cut-out's are built keeping its outline.
        primitive.material.alpha_mode = AlphaMode::Mask { cutoff: 0.5 };
        assert!(wanted(&primitive));
        primitive.material.alpha_mode = AlphaMode::Blend;
        assert!(!wanted(&primitive));
        primitive.material.alpha_mode = AlphaMode::Opaque;
        primitive.joints = vec![[0; 4]; primitive.positions.len()];
        assert!(!wanted(&primitive));
        primitive.joints.clear();
        primitive.indices.truncate(3 * (MIN_TRIANGLES - 1));
        assert!(!wanted(&primitive));
    }

    #[test]
    fn a_project_model_keeps_its_clusters_in_the_mesh_cache() {
        let project = std::env::temp_dir().join(format!(
            "axcenity-cluster-cache-{}",
            axcenity_platform::process_id()
        ));
        let _ = axcenity_platform::fs::remove_dir_all(&project);
        let model = project.join("assets/models/ball.glb");
        axcenity_platform::fs::create_dir_all(model.parent().unwrap()).unwrap();
        axcenity_platform::fs::write(&model, b"model").unwrap();
        let at = InProject {
            project: &project,
            relative: "assets/models/ball.glb",
            bytes: b"model",
        };
        let ball = || {
            let (positions, normals, uvs, indices) = sphere_mesh(128);
            let material = super::super::ModelMaterial::default();
            vec![Primitive::new(positions, normals, uvs, indices, material)]
        };
        let cached = || super::super::lod_cache::cached_meshes(&project, "assets/models/ball.glb");

        let mut made = ball();
        attach(&mut made, Some(at));
        let built = made[0].clusters.clone().expect("clusters");
        assert_eq!(cached().len(), 1, "building writes the cache");
        assert!(cached()[0].ends_with(".axclusters"), "{:?}", cached());

        let mut read = ball();
        attach(&mut read, Some(at));
        assert_eq!(
            read[0].clusters.as_deref(),
            Some(&*built),
            "read back the same"
        );

        // Damaged, it's built again and rewritten.
        axcenity_platform::fs::write(project.join(&cached()[0]), b"AXCLUST").unwrap();
        let mut again = ball();
        attach(&mut again, Some(at));
        assert_eq!(again[0].clusters.as_deref(), Some(&*built));
        assert!(ClusterMesh::from_bytes(&[]).is_none());
        let _ = axcenity_platform::fs::remove_dir_all(project);
    }

    /// What the samples' DamagedHelmet gets, and what loading it costs the
    /// first time (building) and the second (the cache).
    /// `cargo test -p axcenity-assets --release -- --ignored helmet --nocapture`.
    #[test]
    #[ignore = "timing, run by hand"]
    fn helmet_clusters() {
        let samples =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../samples/projects/pbr");
        let project = std::env::temp_dir().join(format!(
            "axcenity-helmet-{}",
            axcenity_platform::process_id()
        ));
        let _ = axcenity_platform::fs::remove_dir_all(&project);
        let folder = project.join("assets/models/DamagedHelmet");
        axcenity_platform::fs::create_dir_all(&folder).unwrap();
        let file = "DamagedHelmet.glb";
        axcenity_platform::fs::copy(
            samples.join("assets/models/DamagedHelmet").join(file),
            folder.join(file),
        )
        .unwrap();
        let relative = "assets/models/DamagedHelmet/DamagedHelmet.glb";
        for run in ["first", "second"] {
            let started = std::time::Instant::now();
            let model = crate::Assets::new(&project)
                .model_blocking(relative)
                .expect("helmet");
            let elapsed = started.elapsed().as_secs_f64();
            for primitive in &model.primitives {
                let Some(mesh) = &primitive.clusters else {
                    println!(
                        "{run} load {elapsed:.2} s: {} triangles, no clusters",
                        primitive.indices.len() / 3
                    );
                    continue;
                };
                println!(
                    "{run} load {elapsed:.2} s: {} triangles -> {} clusters, {} levels, {} groups, \
                     {:.2} MB (triangles {:.2} MB)",
                    primitive.indices.len() / 3,
                    mesh.clusters.len(),
                    mesh.levels,
                    mesh.groups.len(),
                    mesh.heap_bytes() as f64 / 1e6,
                    (primitive.indices.len() * 4) as f64 / 1e6,
                );
            }
        }
        let _ = axcenity_platform::fs::remove_dir_all(project);
    }

    /// How long building takes for a mesh of a million triangles, and how
    /// big the result is. `cargo test -p axcenity-assets --release --
    /// --ignored million --nocapture`.
    #[test]
    #[ignore = "timing, run by hand"]
    fn million_triangles() {
        let (positions, indices) = grid(708);
        let started = std::time::Instant::now();
        let mesh = build(&positions, &[], &[], &indices).expect("clusters");
        println!(
            "{} triangles: {} clusters, {} groups, {} levels, {} nodes, {:.1} MB, {:.2} s",
            indices.len() / 3,
            mesh.clusters.len(),
            mesh.groups.len(),
            mesh.levels,
            mesh.nodes.len(),
            mesh.heap_bytes() as f64 / 1e6,
            started.elapsed().as_secs_f64()
        );
        // The renderer's CPU cost (VG2): 1,024 copies of a million-triangle
        // sphere, 4 units across, in a field 6 units apart seen at 1080
        // pixels from one side. (The grid is too flat: its simplest level
        // is fine enough everywhere.)
        let (positions, normals, uvs, indices) = sphere_mesh(500);
        let mesh = build(&positions, &normals, &uvs, &indices).expect("clusters");
        let view = CutView {
            eye: Vec3::new(0.0, 20.0, -10.0),
            projection: CutProjection::Perspective {
                cot_half_fov: 1.0 / 35f32.to_radians().tan(),
                near: 0.1,
            },
            height_pixels: 1080.0,
            max_error_pixels: 1.0,
        };
        let ranges = mesh.group_ranges().expect("each group's clusters together");
        let fit = Mat4::from_scale(Vec3::splat(4.0));
        let (mut cut, mut clusters, mut triangles) = (Vec::new(), 0, 0u64);
        let started = std::time::Instant::now();
        for index in 0..1024 {
            let (x, z) = ((index % 32) as f32, (index / 32) as f32);
            let at = Mat4::from_translation(Vec3::new(x * 6.0 - 96.0, 0.0, z * 6.0)) * fit;
            cut.clear();
            mesh.cut_in_view(&ranges, &view, &at, |_, _| true, &mut cut);
            clusters += cut.len();
            triangles += cut
                .iter()
                .map(|&index| u64::from(mesh.clusters[index as usize].triangle_count))
                .sum::<u64>();
        }
        println!(
            "1,024 copies cut in {:.2} ms: {clusters} clusters, {triangles} triangles of {}",
            started.elapsed().as_secs_f64() * 1e3,
            1024 * indices.len() as u64 / 3
        );
        // The page kept on the GPU without the full mesh (VG5).
        let started = std::time::Instant::now();
        let depth = mesh.resident_depth().expect("a page");
        let (page, corners) = mesh.page(depth);
        println!(
            "page from depth {depth} in {:.2} ms: {} of {} triangles, {} of {} corners",
            started.elapsed().as_secs_f64() * 1e3,
            page.indices.len() / 3,
            indices.len() / 3,
            corners.len(),
            positions.len()
        );
        // Its simpler copies from cuts (VG6) against simplifying (lod.rs).
        let material = super::super::ModelMaterial::default();
        let mut primitive = Primitive::new(positions, normals, uvs, indices, material);
        primitive.clusters = Some(Arc::new(mesh));
        let started = std::time::Instant::now();
        super::super::lod::copies_from_clusters(&mut primitive);
        let cut = started.elapsed();
        let from_cuts: Vec<usize> = primitive
            .lods
            .iter()
            .map(|copy| copy.indices.len() / 3)
            .collect();
        let started = std::time::Instant::now();
        super::super::lod::simplify_copies(&mut primitive);
        let simplified: Vec<usize> = primitive
            .lods
            .iter()
            .map(|copy| copy.indices.len() / 3)
            .collect();
        println!(
            "copies from cuts in {:.1} ms: {from_cuts:?}; simplified in {:.1} ms: {simplified:?}",
            cut.as_secs_f64() * 1e3,
            started.elapsed().as_secs_f64() * 1e3
        );
    }
}
