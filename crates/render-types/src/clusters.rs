//! Virtualized geometry's data (VG1): a mesh cut into small clusters of
//! triangles, with simpler clusters made from groups of them, all kept
//! together so any part of the mesh can be drawn at the detail its size
//! on screen needs ([`ClusterMesh`]).
//!
//! This is the structure the Nanite talk describes (Brian Karis,
//! "Nanite: A Deep Dive", SIGGRAPH 2021), built by meshoptimizer's
//! cluster LOD code (`assets::model::clusters`): the mesh is cut into
//! clusters of up to [`MAX_CLUSTER_TRIANGLES`]; neighbouring clusters are
//! grouped, each group simplified to about half its triangles with its
//! outer edges kept where they are, and the result cut into new clusters,
//! again and again until one cluster is left. Because a group's outer
//! edges never move, any mix of levels whose groups meet along those edges
//! fits together without cracks.
//!
//! Which clusters to draw (the *cut*) is decided by error alone, so every
//! cluster can choose for itself: a cluster is drawn when the group made
//! from it is too coarse for the view, and the group it was made from
//! (if any) is already fine enough. Each group's error sphere contains the
//! spheres of the groups it was made from and its error is at least
//! theirs, so exactly one level answers yes for every part of the
//! surface ([`ClusterMesh::cut`]).
//!
//! Plain data: `render` draws it, `assets` builds and stores it.

use glam::{Mat4, Vec3};

/// The most triangles a cluster holds.
pub const MAX_CLUSTER_TRIANGLES: u32 = 128;

/// A sphere and how far, at most, the surface inside it moved from the
/// full mesh's, both in the mesh's own space. `error` is `f32::MAX` for a
/// group nothing simpler was made from (the end of its line).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ErrorSphere {
    pub center: [f32; 3],
    pub radius: f32,
    pub error: f32,
}

/// One cluster: up to [`MAX_CLUSTER_TRIANGLES`] triangles of one level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cluster {
    /// Where its corners start in [`ClusterMesh::indices`] (three a triangle).
    pub first_index: u32,
    pub triangle_count: u32,
    /// How many different corners its triangles use.
    pub vertex_count: u32,
    /// The group it's in ([`ClusterMesh::groups`]): what was made from it.
    pub group: u32,
    /// The group it was made from by simplifying, or [`ORIGINAL`] for a
    /// cluster of the full mesh's own triangles.
    pub refined: u32,
    /// A sphere round its own triangles, for culling.
    pub bounds: [f32; 4],
}

/// [`Cluster::refined`] of a cluster of the full mesh.
pub const ORIGINAL: u32 = u32::MAX;

impl Cluster {
    /// The group it was simplified from, or `None` for one of the full
    /// mesh's own clusters.
    pub fn refined(&self) -> Option<u32> {
        (self.refined != ORIGINAL).then_some(self.refined)
    }
}

/// A group of neighbouring clusters, simplified together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterGroup {
    /// How many times its clusters' triangles were simplified (0 for the
    /// full mesh's).
    pub depth: u32,
    /// The bounds and error of the simpler clusters made from it.
    pub simplified: ErrorSphere,
}

/// A node of the tree over the groups that lets a pass skip whole parts
/// of the mesh: nodes `0..levels` are the roots, one a depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClusterNode {
    /// The worst error and a sphere round every group under it.
    pub bounds: ErrorSphere,
    /// A leaf's group, or [`ORIGINAL`] for a node with children.
    pub group: u32,
    pub first_child: u32,
    pub child_count: u32,
}

/// A mesh as clusters at every level of detail, over the mesh's own
/// corners (simplifying only removes corners, it never moves them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClusterMesh {
    pub clusters: Vec<Cluster>,
    pub groups: Vec<ClusterGroup>,
    pub nodes: Vec<ClusterNode>,
    /// The clusters' triangles, as the mesh's corners.
    pub indices: Vec<u32>,
    /// How many depths the groups span (the roots in [`Self::nodes`]).
    pub levels: u32,
    /// How many corners the mesh has: every index is below it.
    pub vertex_count: u32,
}

/// How a view sees a mesh, for choosing its cut ([`ClusterMesh::cut`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CutView {
    /// The eye, in world space (ignored for an orthographic view).
    pub eye: Vec3,
    pub projection: CutProjection,
    /// The view's height in pixels.
    pub height_pixels: f32,
    /// How far, in pixels, a level's surface may be from the full mesh's.
    pub max_error_pixels: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CutProjection {
    /// `cot(vertical field of view / 2)` (a projection matrix's `[1][1]`)
    /// and the near plane's distance.
    Perspective { cot_half_fov: f32, near: f32 },
    /// The height the view covers, in world units (a shadow cascade).
    Orthographic { height: f32 },
}

/// The default [`CutView::max_error_pixels`]: about a pixel, as the
/// Nanite talk aims for.
pub const DEFAULT_MAX_ERROR_PIXELS: f32 = 1.0;

impl CutView {
    /// How many pixels `sphere`'s error covers on screen when the mesh is
    /// placed by `transform`, at most; infinite for the end of a line.
    pub fn error_pixels(&self, sphere: &ErrorSphere, transform: &Mat4) -> f32 {
        if sphere.error == f32::MAX {
            return f32::INFINITY;
        }
        let scale = max_scale(transform);
        let error = sphere.error * scale;
        match self.projection {
            CutProjection::Perspective { cot_half_fov, near } => {
                let center = transform.transform_point3(Vec3::from(sphere.center));
                let distance = (center.distance(self.eye) - sphere.radius * scale).max(near);
                error / distance * cot_half_fov * 0.5 * self.height_pixels
            }
            CutProjection::Orthographic { height } => error / height * self.height_pixels,
        }
    }

    fn fine_enough(&self, sphere: &ErrorSphere, transform: &Mat4) -> bool {
        self.error_pixels(sphere, transform) <= self.max_error_pixels
    }
}

/// The most a transform stretches any direction.
fn max_scale(transform: &Mat4) -> f32 {
    transform
        .x_axis
        .truncate()
        .length()
        .max(transform.y_axis.truncate().length())
        .max(transform.z_axis.truncate().length())
}

impl ClusterMesh {
    /// The clusters to draw for `view` with the mesh placed by
    /// `transform`, in rising order: one level for every part of the
    /// surface, the simplest whose error is within the view's limit.
    pub fn cut(&self, view: &CutView, transform: &Mat4) -> Vec<u32> {
        let fine: Vec<bool> = self
            .groups
            .iter()
            .map(|group| view.fine_enough(&group.simplified, transform))
            .collect();
        (0..self.clusters.len() as u32)
            .filter(|&index| {
                let cluster = &self.clusters[index as usize];
                !fine[cluster.group as usize]
                    && cluster
                        .refined()
                        .is_none_or(|refined| fine[refined as usize])
            })
            .collect()
    }

    /// [`Self::cut`] found by walking [`Self::nodes`] from each depth's
    /// root and skipping every node that is already fine enough: what a
    /// GPU pass does. Gives the same clusters, in rising order.
    pub fn cut_by_tree(&self, view: &CutView, transform: &Mat4) -> Vec<u32> {
        let mut found = Vec::new();
        let mut stack: Vec<u32> = (0..self.levels.min(self.nodes.len() as u32)).collect();
        let mut groups = Vec::new();
        while let Some(node) = stack.pop() {
            let node = &self.nodes[node as usize];
            if view.fine_enough(&node.bounds, transform) {
                continue;
            }
            if node.group != ORIGINAL {
                groups.push(node.group);
            } else {
                stack.extend(node.first_child..node.first_child + node.child_count);
            }
        }
        let mut in_group = vec![Vec::new(); self.groups.len()];
        for (index, cluster) in self.clusters.iter().enumerate() {
            in_group[cluster.group as usize].push(index as u32);
        }
        for group in groups {
            if view.fine_enough(&self.groups[group as usize].simplified, transform) {
                continue;
            }
            found.extend(in_group[group as usize].iter().copied().filter(|&index| {
                self.clusters[index as usize]
                    .refined()
                    .is_none_or(|refined| {
                        view.fine_enough(&self.groups[refined as usize].simplified, transform)
                    })
            }));
        }
        found.sort_unstable();
        found
    }

    /// Each group's clusters, as a range of [`Self::clusters`]: the builder
    /// lists a group's clusters together. `None` if some group's aren't.
    pub fn group_ranges(&self) -> Option<Vec<std::ops::Range<u32>>> {
        let mut ranges: Vec<Option<std::ops::Range<u32>>> = vec![None; self.groups.len()];
        let mut index = 0;
        while index < self.clusters.len() {
            let group = self.clusters[index].group;
            let start = index;
            while self
                .clusters
                .get(index)
                .is_some_and(|cluster| cluster.group == group)
            {
                index += 1;
            }
            let range = ranges.get_mut(group as usize)?;
            if range.is_some() {
                return None;
            }
            *range = Some(start as u32..index as u32);
        }
        Some(
            ranges
                .into_iter()
                .map(|range| range.unwrap_or(0..0))
                .collect(),
        )
    }

    /// [`Self::cut_by_tree`] for a view that sees only part of the mesh:
    /// nodes and clusters whose sphere, placed by `transform`, isn't
    /// `visible` (a world-space center and radius) are left out. Appends
    /// to `out`, in the order found; `ranges` is [`Self::group_ranges`].
    pub fn cut_in_view(
        &self,
        ranges: &[std::ops::Range<u32>],
        view: &CutView,
        transform: &Mat4,
        visible: impl Fn(Vec3, f32) -> bool,
        out: &mut Vec<u32>,
    ) {
        self.cut_in_view_down_to(ranges, (view, transform), visible, 0, out);
    }

    /// [`Self::cut_in_view`] with only the clusters of groups at depth
    /// `finest` or more to draw (a [`Self::page`] of them): where the view
    /// would want finer ones, it draws those of depth `finest`, which
    /// still meet without cracks (a group below `finest` counts as fine
    /// enough). True if it did, so the view wants finer clusters.
    pub fn cut_in_view_down_to(
        &self,
        ranges: &[std::ops::Range<u32>],
        (view, transform): (&CutView, &Mat4),
        visible: impl Fn(Vec3, f32) -> bool,
        finest: u32,
        out: &mut Vec<u32>,
    ) -> bool {
        let scale = max_scale(transform);
        let mut held_back = false;
        let seen = |center: [f32; 3], radius: f32| {
            visible(
                transform.transform_point3(Vec3::from(center)),
                radius * scale,
            )
        };
        let mut stack: Vec<u32> = (0..self.levels.min(self.nodes.len() as u32)).collect();
        while let Some(node) = stack.pop() {
            let node = &self.nodes[node as usize];
            if view.fine_enough(&node.bounds, transform)
                || !seen(node.bounds.center, node.bounds.radius)
            {
                continue;
            }
            if node.group == ORIGINAL {
                stack.extend(node.first_child..node.first_child + node.child_count);
                continue;
            }
            let group = node.group as usize;
            if self.groups[group].depth < finest
                || view.fine_enough(&self.groups[group].simplified, transform)
            {
                continue;
            }
            for index in ranges[group].clone() {
                let cluster = &self.clusters[index as usize];
                let drawn = cluster.refined().is_none_or(|refined| {
                    let refined = &self.groups[refined as usize];
                    let fine = view.fine_enough(&refined.simplified, transform);
                    let finer_missing = !fine && refined.depth < finest;
                    held_back |= finer_missing;
                    fine || finer_missing
                });
                let [x, y, z, radius] = cluster.bounds;
                if drawn && seen([x, y, z], radius) {
                    out.push(index);
                }
            }
        }
        held_back
    }

    /// The clusters of the cut whose every part is within `error` (in the
    /// mesh's own units) of the full mesh: one level of the whole mesh at
    /// a fixed error, crack-free as any cut, to use as a simpler copy of
    /// it (VG6).
    pub fn cut_at_error(&self, error: f32) -> Vec<u32> {
        let view = CutView {
            eye: Vec3::ZERO,
            projection: CutProjection::Orthographic {
                height: error.max(f32::MIN_POSITIVE),
            },
            height_pixels: 1.0,
            max_error_pixels: 1.0,
        };
        self.cut(&view, &Mat4::IDENTITY)
    }

    /// The fixed-error cut ([`Self::cut_at_error`]) of the least error that
    /// has at most `triangles` triangles, or `None` if even the simplest
    /// level has more.
    pub fn cut_to(&self, triangles: u32) -> Option<Vec<u32>> {
        let mut errors: Vec<f32> = std::iter::once(0.0)
            .chain(self.groups.iter().map(|group| group.simplified.error))
            .filter(|error| *error < f32::MAX)
            .collect();
        errors.sort_by(f32::total_cmp);
        errors.dedup();
        let count = |cut: &[u32]| -> u64 {
            cut.iter()
                .map(|&index| u64::from(self.clusters[index as usize].triangle_count))
                .sum()
        };
        // The more error, the fewer triangles: the first that fits.
        let fits = |error: f32| count(&self.cut_at_error(error)) <= u64::from(triangles);
        let first = errors.partition_point(|&error| !fits(error));
        errors.get(first).map(|&error| self.cut_at_error(error))
    }

    /// The depth from which this mesh's clusters are kept on the GPU even
    /// while no view needs finer ones (VG5): the shallowest whose groups
    /// and every deeper one's hold at most a quarter of the full mesh's
    /// triangles (levels about halve, so about the second level on). `None` for a mesh with no such depth (a single level).
    pub fn resident_depth(&self) -> Option<u32> {
        let deepest = self.groups.iter().map(|group| group.depth).max()?;
        let mut by_depth = vec![0u64; deepest as usize + 1];
        for cluster in &self.clusters {
            by_depth[self.groups[cluster.group as usize].depth as usize] +=
                u64::from(cluster.triangle_count);
        }
        let full = by_depth[0];
        let mut deeper = 0;
        let mut resident = None;
        for depth in (1..=deepest).rev() {
            deeper += by_depth[depth as usize];
            if deeper * 4 > full {
                break;
            }
            resident = Some(depth);
        }
        resident.filter(|_| deeper > 0)
    }

    /// The clusters of groups at depth `finest` or more, as a mesh of their
    /// own (a page that stays on the GPU), and the corners it keeps: each
    /// of its corners is the one of this mesh's at that place. Its clusters
    /// are this mesh's, in the same places, those shallower than `finest`
    /// left empty, so a cut of it ([`Self::cut_in_view_down_to`] with
    /// `finest`) names the same clusters.
    pub fn page(&self, finest: u32) -> (ClusterMesh, Vec<u32>) {
        let mut corners = Vec::new();
        // Each of this mesh's corners' place in the page, once it has one.
        let mut place = vec![u32::MAX; self.vertex_count as usize];
        let mut indices = Vec::new();
        let clusters = self
            .clusters
            .iter()
            .map(|cluster| {
                if self.groups[cluster.group as usize].depth < finest {
                    return Cluster {
                        first_index: 0,
                        triangle_count: 0,
                        vertex_count: 0,
                        ..*cluster
                    };
                }
                let first = cluster.first_index as usize;
                let own = &self.indices[first..first + cluster.triangle_count as usize * 3];
                let first_index = indices.len() as u32;
                indices.extend(own.iter().map(|&corner| {
                    let at = &mut place[corner as usize];
                    if *at == u32::MAX {
                        *at = corners.len() as u32;
                        corners.push(corner);
                    }
                    *at
                }));
                Cluster {
                    first_index,
                    ..*cluster
                }
            })
            .collect();
        let page = ClusterMesh {
            clusters,
            groups: self.groups.clone(),
            nodes: self.nodes.clone(),
            indices,
            levels: self.levels,
            vertex_count: corners.len() as u32,
        };
        (page, corners)
    }

    /// The triangles of `clusters`, as the mesh's corners.
    pub fn triangles_of(&self, clusters: &[u32]) -> Vec<u32> {
        let mut indices = Vec::new();
        for &index in clusters {
            let cluster = &self.clusters[index as usize];
            let first = cluster.first_index as usize;
            indices.extend_from_slice(
                &self.indices[first..first + cluster.triangle_count as usize * 3],
            );
        }
        indices
    }

    /// The clusters of the full mesh, and of the simplest level: what a
    /// view nearer or farther than any limit draws.
    pub fn finest(&self) -> Vec<u32> {
        (0..self.clusters.len() as u32)
            .filter(|&index| self.clusters[index as usize].refined().is_none())
            .collect()
    }

    /// How many triangles the full mesh has.
    pub fn source_triangles(&self) -> u32 {
        self.clusters
            .iter()
            .filter(|cluster| cluster.refined().is_none())
            .map(|cluster| cluster.triangle_count)
            .sum()
    }

    /// The bytes it holds.
    pub fn heap_bytes(&self) -> usize {
        size_of_val(self.clusters.as_slice())
            + size_of_val(self.groups.as_slice())
            + size_of_val(self.nodes.as_slice())
            + size_of_val(self.indices.as_slice())
    }

    /// Whether every number in it points where it should: each cluster's
    /// triangles inside [`Self::indices`] and at most
    /// [`MAX_CLUSTER_TRIANGLES`], each index below [`Self::vertex_count`],
    /// each group and node named by another one there. A mesh read from a
    /// file is checked with this before it's used.
    pub fn is_whole(&self) -> bool {
        let groups = self.groups.len() as u64;
        let nodes = self.nodes.len() as u64;
        let indices = self.indices.len() as u64;
        self.clusters.iter().all(|cluster| {
            u64::from(cluster.group) < groups
                && cluster
                    .refined()
                    .is_none_or(|refined| u64::from(refined) < groups)
                && cluster.triangle_count <= MAX_CLUSTER_TRIANGLES
                && u64::from(cluster.first_index) + u64::from(cluster.triangle_count) * 3 <= indices
        }) && self.nodes.iter().all(|node| {
            if node.group == ORIGINAL {
                u64::from(node.first_child) + u64::from(node.child_count) <= nodes
            } else {
                u64::from(node.group) < groups
            }
        }) && u64::from(self.levels) <= nodes
            && self.is_forest()
            && self.indices.iter().all(|&index| index < self.vertex_count)
            && self.indices.len().is_multiple_of(3)
    }

    /// Whether the nodes form trees from the roots: no root is anyone's
    /// child and no node has two parents, so a walk ends.
    fn is_forest(&self) -> bool {
        let mut parents = vec![0u8; self.nodes.len()];
        for node in &self.nodes {
            if node.group != ORIGINAL {
                continue;
            }
            for child in node.first_child..node.first_child + node.child_count {
                let child = child as usize;
                if child < self.levels as usize || parents[child] > 0 {
                    return false;
                }
                parents[child] = 1;
            }
        }
        true
    }

    /// The mesh as bytes ([`Self::from_bytes`] reads them back): counts,
    /// then each table's numbers, little-endian.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + self.heap_bytes());
        let u32 = |out: &mut Vec<u8>, value: u32| out.extend_from_slice(&value.to_le_bytes());
        out.extend_from_slice(BYTES_MAGIC);
        for count in [
            self.clusters.len() as u32,
            self.groups.len() as u32,
            self.nodes.len() as u32,
            self.indices.len() as u32,
            self.levels,
            self.vertex_count,
        ] {
            u32(&mut out, count);
        }
        for cluster in &self.clusters {
            for value in [
                cluster.first_index,
                cluster.triangle_count,
                cluster.vertex_count,
                cluster.group,
                cluster.refined,
            ] {
                u32(&mut out, value);
            }
            for value in cluster.bounds {
                u32(&mut out, value.to_bits());
            }
        }
        let sphere = |out: &mut Vec<u8>, sphere: &ErrorSphere| {
            for value in sphere
                .center
                .into_iter()
                .chain([sphere.radius, sphere.error])
            {
                out.extend_from_slice(&value.to_bits().to_le_bytes());
            }
        };
        for group in &self.groups {
            u32(&mut out, group.depth);
            sphere(&mut out, &group.simplified);
        }
        for node in &self.nodes {
            sphere(&mut out, &node.bounds);
            for value in [node.group, node.first_child, node.child_count] {
                u32(&mut out, value);
            }
        }
        for &index in &self.indices {
            u32(&mut out, index);
        }
        out
    }

    /// [`Self::to_bytes`]'s mesh back, if the bytes are whole and
    /// [`Self::is_whole`]; `None` for anything else, never a panic.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut reader = Reader {
            bytes: bytes.strip_prefix(BYTES_MAGIC)?,
        };
        let [clusters, groups, nodes, indices, levels, vertex_count] =
            [(); 6].map(|()| reader.u32());
        let (clusters, groups, nodes, indices) = (
            clusters? as usize,
            groups? as usize,
            nodes? as usize,
            indices? as usize,
        );
        // Each table's size checked against what's left before any is made.
        let needed = clusters as u64 * CLUSTER_BYTES
            + groups as u64 * GROUP_BYTES
            + nodes as u64 * NODE_BYTES
            + indices as u64 * 4;
        if needed != reader.bytes.len() as u64 {
            return None;
        }
        let mut mesh = ClusterMesh {
            levels: levels?,
            vertex_count: vertex_count?,
            ..Default::default()
        };
        for _ in 0..clusters {
            let [first_index, triangle_count, vertex_count, group, refined] =
                [(); 5].map(|()| reader.u32());
            mesh.clusters.push(Cluster {
                first_index: first_index?,
                triangle_count: triangle_count?,
                vertex_count: vertex_count?,
                group: group?,
                refined: refined?,
                bounds: [reader.f32()?, reader.f32()?, reader.f32()?, reader.f32()?],
            });
        }
        for _ in 0..groups {
            mesh.groups.push(ClusterGroup {
                depth: reader.u32()?,
                simplified: reader.sphere()?,
            });
        }
        for _ in 0..nodes {
            mesh.nodes.push(ClusterNode {
                bounds: reader.sphere()?,
                group: reader.u32()?,
                first_child: reader.u32()?,
                child_count: reader.u32()?,
            });
        }
        mesh.indices = (0..indices).map(|_| reader.u32()).collect::<Option<_>>()?;
        mesh.is_whole().then_some(mesh)
    }
}

/// What [`ClusterMesh::to_bytes`] starts with; the last byte is its version.
const BYTES_MAGIC: &[u8; 8] = b"AXCLUS\0\x01";
const CLUSTER_BYTES: u64 = 9 * 4;
const GROUP_BYTES: u64 = 6 * 4;
const NODE_BYTES: u64 = 8 * 4;

struct Reader<'a> {
    bytes: &'a [u8],
}

impl Reader<'_> {
    fn u32(&mut self) -> Option<u32> {
        let (word, rest) = self.bytes.split_first_chunk::<4>()?;
        self.bytes = rest;
        Some(u32::from_le_bytes(*word))
    }

    fn f32(&mut self) -> Option<f32> {
        self.u32().map(f32::from_bits)
    }

    fn sphere(&mut self) -> Option<ErrorSphere> {
        Some(ErrorSphere {
            center: [self.f32()?, self.f32()?, self.f32()?],
            radius: self.f32()?,
            error: self.f32()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two levels by hand: four clusters of the full mesh in one group,
    /// simplified to one cluster in a terminal group.
    fn two_levels() -> ClusterMesh {
        let sphere = |error| ErrorSphere {
            center: [0.0; 3],
            radius: 1.0,
            error,
        };
        let full = |first| Cluster {
            first_index: first,
            triangle_count: 1,
            vertex_count: 3,
            group: 0,
            refined: ORIGINAL,
            bounds: [0.0, 0.0, 0.0, 1.0],
        };
        ClusterMesh {
            clusters: vec![
                full(0),
                full(3),
                full(6),
                full(9),
                Cluster {
                    first_index: 12,
                    group: 1,
                    refined: 0,
                    ..full(12)
                },
            ],
            groups: vec![
                ClusterGroup {
                    depth: 0,
                    simplified: sphere(0.01),
                },
                ClusterGroup {
                    depth: 1,
                    simplified: sphere(f32::MAX),
                },
            ],
            nodes: vec![
                ClusterNode {
                    bounds: sphere(0.01),
                    group: 0,
                    first_child: 0,
                    child_count: 0,
                },
                ClusterNode {
                    bounds: sphere(f32::MAX),
                    group: 1,
                    first_child: 0,
                    child_count: 0,
                },
            ],
            indices: (0..15).map(|index| index % 5).collect(),
            levels: 2,
            vertex_count: 5,
        }
    }

    fn view_from(distance: f32) -> CutView {
        CutView {
            eye: Vec3::new(0.0, 0.0, distance),
            projection: CutProjection::Perspective {
                cot_half_fov: 1.0,
                near: 0.1,
            },
            height_pixels: 1000.0,
            max_error_pixels: 1.0,
        }
    }

    #[test]
    fn near_draws_the_full_mesh_and_far_its_simplest_level() {
        let mesh = two_levels();
        // 0.01 of error at 3 - 1 = 2 units covers 2.5 pixels.
        assert_eq!(mesh.cut(&view_from(3.0), &Mat4::IDENTITY), [0, 1, 2, 3]);
        // At 100 units it covers 0.05 pixels.
        assert_eq!(mesh.cut(&view_from(100.0), &Mat4::IDENTITY), [4]);
        // Ten times bigger, it's as near as a tenth of the distance.
        let big = Mat4::from_scale(Vec3::splat(10.0));
        assert_eq!(mesh.cut(&view_from(30.0), &big), [0, 1, 2, 3]);
    }

    #[test]
    fn the_tree_finds_the_same_clusters() {
        let mesh = two_levels();
        for distance in [1.0, 3.0, 5.0, 10.0, 100.0] {
            let view = view_from(distance);
            assert_eq!(
                mesh.cut_by_tree(&view, &Mat4::IDENTITY),
                mesh.cut(&view, &Mat4::IDENTITY)
            );
        }
    }

    #[test]
    fn a_view_that_sees_everything_cuts_what_the_tree_does() {
        let mesh = two_levels();
        let ranges = mesh.group_ranges().expect("groups together");
        assert_eq!(ranges, [0..4, 4..5]);
        for distance in [3.0, 100.0] {
            let view = view_from(distance);
            let mut found = Vec::new();
            mesh.cut_in_view(&ranges, &view, &Mat4::IDENTITY, |_, _| true, &mut found);
            found.sort_unstable();
            assert_eq!(found, mesh.cut(&view, &Mat4::IDENTITY));
            let mut none = Vec::new();
            mesh.cut_in_view(&ranges, &view, &Mat4::IDENTITY, |_, _| false, &mut none);
            assert!(none.is_empty());
        }
    }

    #[test]
    fn an_orthographic_view_counts_error_against_its_height() {
        let mesh = two_levels();
        let view = |height| CutView {
            projection: CutProjection::Orthographic { height },
            ..view_from(0.0)
        };
        // 0.01 in a 5-unit view 1,000 pixels high is 2 pixels.
        assert_eq!(mesh.cut(&view(5.0), &Mat4::IDENTITY), [0, 1, 2, 3]);
        assert_eq!(mesh.cut(&view(50.0), &Mat4::IDENTITY), [4]);
    }

    #[test]
    fn bytes_read_back_and_damaged_bytes_are_refused() {
        let mesh = two_levels();
        let bytes = mesh.to_bytes();
        assert_eq!(ClusterMesh::from_bytes(&bytes), Some(mesh.clone()));
        // Cut short, longer, or with an index past the corners.
        assert_eq!(ClusterMesh::from_bytes(&bytes[..bytes.len() - 1]), None);
        assert_eq!(
            ClusterMesh::from_bytes(&[bytes.as_slice(), &[0]].concat()),
            None
        );
        let mut bad = mesh.clone();
        bad.indices[0] = 5;
        assert_eq!(ClusterMesh::from_bytes(&bad.to_bytes()), None);
        let mut bad = mesh;
        bad.clusters[4].refined = 7;
        assert_eq!(ClusterMesh::from_bytes(&bad.to_bytes()), None);
        // A count far larger than the bytes allocates nothing.
        let mut huge = bytes.clone();
        huge[8..12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(ClusterMesh::from_bytes(&huge), None);
    }

    #[test]
    fn a_page_cuts_its_own_level_where_finer_ones_are_wanted() {
        let mesh = two_levels();
        let ranges = mesh.group_ranges().unwrap();
        assert_eq!(
            mesh.resident_depth(),
            Some(1),
            "1 triangle of 4 is a quarter"
        );
        let (page, corners) = mesh.page(1);
        assert!(page.is_whole());
        assert_eq!(page.clusters[4].triangle_count, 1);
        assert!(
            page.clusters[..4]
                .iter()
                .all(|cluster| cluster.triangle_count == 0)
        );
        // Its corners are the full mesh's it uses.
        let own: Vec<u32> = page
            .triangles_of(&[4])
            .iter()
            .map(|&at| corners[at as usize])
            .collect();
        assert_eq!(own, mesh.triangles_of(&[4]));
        let cut = |mesh: &ClusterMesh, distance: f32, finest| {
            let mut found = Vec::new();
            let view = view_from(distance);
            let held = mesh.cut_in_view_down_to(
                &ranges,
                (&view, &Mat4::IDENTITY),
                |_, _| true,
                finest,
                &mut found,
            );
            (found, held)
        };
        // Far away the page's cut is the full mesh's.
        assert_eq!(cut(&page, 100.0, 1), (vec![4], false));
        assert_eq!(cut(&mesh, 100.0, 0), (vec![4], false));
        // Near, it draws its own level and says finer ones are wanted.
        assert_eq!(cut(&page, 3.0, 1), (vec![4], true));
        assert_eq!(cut(&mesh, 3.0, 0), (vec![0, 1, 2, 3], false));
    }

    #[test]
    fn a_mesh_of_one_level_keeps_no_page() {
        let mut mesh = two_levels();
        mesh.clusters.truncate(4);
        mesh.groups[0].simplified.error = f32::MAX;
        assert_eq!(mesh.resident_depth(), None);
    }

    #[test]
    fn a_fixed_error_cut_is_one_level_and_fits_its_triangles() {
        let mesh = two_levels();
        assert_eq!(mesh.cut_at_error(0.0), [0, 1, 2, 3]);
        assert_eq!(mesh.cut_at_error(0.01), [4]);
        assert_eq!(mesh.cut_to(4), Some(vec![0, 1, 2, 3]));
        assert_eq!(mesh.cut_to(2), Some(vec![4]));
        assert_eq!(mesh.cut_to(0), None);
    }
}
