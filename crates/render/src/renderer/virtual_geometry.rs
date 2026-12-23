//! Virtual geometry (VG2, docs/rendering/virtual-geometry.md): a mesh with
//! clusters ([`MeshSource::clusters`]) is drawn by the camera as the
//! clusters fine enough for the pixels they cover, picked on the CPU each
//! frame for each item ([`ClusterMesh::cut_in_view`]) and drawn with one
//! indirect draw call a batch, each cluster an instance of the item's
//! (`first_instance`). Its simpler copies are still made: the shadow
//! passes, the camera's reflection probe and motion vectors draw them, as
//! does every pass on a GPU without indirect draws that start at an
//! instance (`Features::INDIRECT_FIRST_INSTANCE`), or while the variable
//! [`OFF_VARIABLE`] is set. The camera's reflection probe still draws the
//! copies.
//!
//! Each shadow view casts a whole caster with clusters as its own cut of
//! them for that view (VG4, [`VirtualGeometry::plan_shadows`]): by its size
//! in the view's map, from the sun's box or the lamp's eye.
//!
//! A clustered mesh keeps only its page on the GPU while nothing needs
//! more (VG5, [`ClusterPage`]): the clusters from its
//! [`ClusterMesh::resident_depth`] on, with the corners they use. Its full
//! mesh goes up once a cut wants finer clusters than the page has, and
//! is freed with the other undrawn meshes; until it's there, cuts are held
//! at the page's finest level, which still meets without cracks.
//!
//! A clustered item switches its level of detail with no cross-fade
//! (`LodStates::without_fades`), so it is drawn once.

use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use rustc_hash::{FxHashMap, FxHashSet};
use wgpu::util::DrawIndexedIndirectArgs;

use super::cluster_culling::ClusterCulling;
use super::culling::{Frustum, ShadowView, Sphere};
use super::lighting::{CasterGroup, FrameUses, ViewCasters};
use super::lod::Draw;
use super::temporal::Moved;
use super::types::{Batch, Counted, GpuBytes, GpuMesh, InstanceRaw, MeshKey};
use crate::clusters::{ClusterMesh, CutProjection, CutView, DEFAULT_MAX_ERROR_PIXELS};
use crate::{MeshSource, Shape};

/// Set (to anything) to draw every mesh with its simpler copies.
pub(super) const OFF_VARIABLE: &str = "AXCENITY_NO_VIRTUAL_GEOMETRY";

/// A mesh's clusters on the GPU: their indices, in the order and format of
/// the mesh's own (`GpuMesh::index_format`), into its corners.
pub(super) struct GpuClusters {
    pub(super) indices: wgpu::Buffer,
    pub(super) format: wgpu::IndexFormat,
    pub(super) mesh: Arc<ClusterMesh>,
    /// Each group's clusters ([`ClusterMesh::group_ranges`]).
    pub(super) ranges: Vec<Range<u32>>,
    _bytes: Counted,
}

/// `source`'s clusters, to go with the mesh uploaded from it, or `None`
/// for a mesh with none, or with clusters that don't fit its corners
/// (a warning).
pub(super) fn upload(
    device: &wgpu::Device,
    bytes: &GpuBytes,
    source: &dyn MeshSource,
    format: wgpu::IndexFormat,
) -> Option<GpuClusters> {
    let mesh = source.clusters()?;
    let corners = source.positions().len();
    let fits = mesh.vertex_count as usize == corners
        && mesh.indices.iter().all(|&index| (index as usize) < corners);
    let ranges = mesh.group_ranges().filter(|_| fits);
    let Some(ranges) = ranges else {
        log::warn!(
            "mesh #{}'s clusters don't fit it, so it's drawn without them",
            source.key()
        );
        return None;
    };
    let indices = super::gpu::index_buffer(
        device,
        "mesh clusters",
        &super::gpu::index_bytes(&mesh.indices, format),
    );
    Some(GpuClusters {
        _bytes: bytes.count(indices.size()),
        indices,
        format,
        mesh: mesh.clone(),
        ranges,
    })
}

/// A clustered mesh's page (VG5): the clusters of its groups from its
/// [`ClusterMesh::resident_depth`] on, as a mesh of their own over only the
/// corners they use ([`ClusterMesh::page`]). Its indices are its clusters'
/// (drawn only as clusters, never whole: its levels overlap).
pub(super) struct ClusterPage {
    key: u64,
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    tangents: Vec<[f32; 4]>,
    foliage: Vec<[f32; 4]>,
    clusters: Arc<ClusterMesh>,
}

impl ClusterPage {
    /// `source`'s page and the depth its clusters start at, or `None` for
    /// a mesh without clusters, or whose levels are too few to keep fewer.
    fn of(source: &dyn MeshSource) -> Option<(Self, u32)> {
        let mesh = source.clusters()?;
        let depth = mesh.resident_depth()?;
        let (page, corners) = mesh.page(depth);
        let positions = source.positions();
        if corners
            .iter()
            .any(|&corner| corner as usize >= positions.len())
        {
            return None;
        }
        fn pick<T: Copy>(all: &[T], corners: &[u32]) -> Vec<T> {
            if all.is_empty() {
                return Vec::new();
            }
            corners.iter().map(|&corner| all[corner as usize]).collect()
        }
        let page = Self {
            key: page_key(source.key()),
            positions: pick(positions, &corners),
            normals: pick(source.normals(), &corners),
            uvs: pick(source.uvs(), &corners),
            tangents: pick(source.tangents(), &corners),
            foliage: pick(source.foliage(), &corners),
            clusters: Arc::new(page),
        };
        Some((page, depth))
    }
}

impl MeshSource for ClusterPage {
    fn key(&self) -> u64 {
        self.key
    }
    fn positions(&self) -> &[[f32; 3]] {
        &self.positions
    }
    fn normals(&self) -> &[[f32; 3]] {
        &self.normals
    }
    fn uvs(&self) -> &[[f32; 2]] {
        &self.uvs
    }
    fn tangents(&self) -> &[[f32; 4]] {
        &self.tangents
    }
    fn indices(&self) -> &[u32] {
        &self.clusters.indices
    }
    fn foliage(&self) -> &[[f32; 4]] {
        &self.foliage
    }
    fn clusters(&self) -> Option<&Arc<ClusterMesh>> {
        Some(&self.clusters)
    }
}

/// The key of the page of the mesh with key `key`.
fn page_key(key: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = rustc_hash::FxHasher::default();
    (key, "cluster page").hash(&mut hasher);
    hasher.finish()
}

/// A mesh's page, kept while its items are drawn.
struct Page {
    /// `None` for a mesh with no page: its full mesh is always wanted.
    source: Option<Arc<dyn MeshSource>>,
    depth: u32,
    used: u64,
}

/// How many pages are made a frame, at most: each reads its mesh's
/// clusters once, which for a million triangles takes a few milliseconds.
const PAGES_A_FRAME: usize = 2;

/// Frames a page no item drew is kept for before it's forgotten.
const PAGE_KEPT_FRAMES: u64 = 600;

/// Whether `device` can draw clusters, and they aren't turned off.
pub(super) fn available(device: &wgpu::Device) -> bool {
    device
        .features()
        .contains(wgpu::Features::INDIRECT_FIRST_INSTANCE)
        && std::env::var_os(OFF_VARIABLE).is_none()
}

/// A batch drawn as clusters: its draws in the frame's indirect buffer.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct VirtualDraws {
    /// Its draws' places in [`VirtualGeometry`]'s buffer.
    pub(super) args: Range<u32>,
    /// The triangles they draw, every instance's.
    pub(super) triangles: u64,
}

/// What the camera's clusters came to in a frame, for [`crate::RenderStats`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct VirtualCounts {
    /// Items drawn as clusters.
    pub(super) items: u32,
    /// Clusters they drew.
    pub(super) clusters: u32,
    /// The indirect draws those came to: a run of clusters one after
    /// another in the index buffer is one draw.
    pub(super) draws: u32,
    /// Clusters the shadow views drew, every view's.
    pub(super) shadow_clusters: u32,
    /// Items the camera drew from their mesh's page, its full mesh not on
    /// the GPU.
    pub(super) page_items: u32,
}

/// A shadow view's casters, as the frame draws them: each group of
/// casters, as [`ViewCasters::groups`] has it but counted among all the
/// frame's instances, how many were left out, and how many groups are
/// still.
pub(super) type CastersByView = (Vec<(CasterGroup, Range<u32>)>, u32, usize);

/// How a shadow view sees meshes, for their cuts, from its view and
/// projection `matrix` and its map's `size` in texels: an orthographic box
/// (the sun's cascades) by the height it covers, a perspective view (a
/// lamp's) from its eye.
pub(super) fn shadow_cut_view(matrix: Mat4, size: u32) -> CutView {
    // Clip space's y is the view's y scaled: by `2 / height` in a box, by
    // the field of view's cotangent in a perspective view (its rotation's
    // rows are unit long).
    let across = matrix.row(1).truncate().length().max(1e-12);
    let perspective = matrix.row(3).truncate().length_squared() > 1e-12;
    let projection = if perspective {
        CutProjection::Perspective {
            cot_half_fov: across,
            near: super::types::NEAR_PLANE,
        }
    } else {
        CutProjection::Orthographic {
            height: 2.0 / across,
        }
    };
    // A perspective view's eye is the point it takes to w = 0 at the
    // centre: what its inverse takes (0, 0, 1, 0) to.
    let eye = matrix.inverse() * glam::Vec4::Z;
    let eye = if eye.w.abs() > 1e-12 {
        eye.truncate() / eye.w
    } else {
        Vec3::ZERO
    };
    CutView {
        eye,
        projection,
        height_pixels: size as f32,
        max_error_pixels: DEFAULT_MAX_ERROR_PIXELS,
    }
}

/// The frame's indirect draws, kept between frames for their buffer.
#[derive(Default)]
pub(super) struct VirtualGeometry {
    /// Whether the device draws clusters ([`available`]).
    pub(super) on: bool,
    args: Vec<DrawIndexedIndirectArgs>,
    buffer: Option<wgpu::Buffer>,
    /// The clusters an item's cut picks, kept for its memory.
    cut: Vec<u32>,
    /// The full mesh each mesh of a batch drawn as clusters was drawn
    /// with this frame, by the mesh the batch had.
    adopted: FxHashMap<MeshKey, MeshKey>,
    /// The moving items' runs drawn as clusters in the motion pass, by
    /// their first motion instance: their draws and their full mesh.
    motion: Vec<(u32, Range<u32>, MeshKey)>,
    /// Each shadow view's groups of casters drawn as clusters, by their
    /// first instance (every view's instances are the frame's own).
    shadows: FxHashMap<u32, VirtualDraws>,
    /// Each clustered mesh's page, by its full mesh's key, and each page's
    /// full mesh by the page's key.
    pages: FxHashMap<u64, Page>,
    full_of_page: FxHashMap<u64, u64>,
    /// The meshes whose cuts wanted finer clusters than their pages have,
    /// this frame and the last (whose full meshes go up this frame).
    wanted: FxHashSet<u64>,
    wanted_before: FxHashSet<u64>,
    pub(super) counts: VirtualCounts,
    /// Occlusion culling on the GPU (VG3), where the device can.
    pub(super) culling: Option<ClusterCulling>,
    /// This frame's: whether its clusters are culled (a frame with a
    /// prepass), each camera draw's world-space sphere, and the camera,
    /// prepass size and frame they're for.
    culled: Option<Culled>,
    spheres: Vec<[f32; 4]>,
}

/// What a frame whose clusters are culled culls them for.
#[derive(Clone, Copy)]
pub(super) struct Culled {
    /// The camera's view and projection, without TAA's jitter.
    pub(super) camera: (Mat4, Mat4),
    pub(super) depth_size: (u32, u32),
    pub(super) frame: u64,
}

/// Which pass draws a batch ([`VirtualGeometry::draw`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    /// The prepass: with culling, phase 1's clusters.
    Prepass,
    /// The second prepass: phase 2's clusters, while culling.
    SecondPrepass,
    /// The scene pass and outlines: every cluster drawn.
    Scene,
}

/// The bytes of one indirect indexed draw.
const ARGS_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;

impl VirtualGeometry {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let on = available(device);
        Self {
            on,
            culling: (on
                && super::cluster_culling::available(device)
                && super::cluster_culling::chosen())
            .then(|| ClusterCulling::new(device)),
            ..Self::default()
        }
    }

    /// Makes the pages of the clustered meshes `draws` draw that have none
    /// yet ([`PAGES_A_FRAME`] at most), and returns every page drawn, to go
    /// up to the GPU; adds to `uses` the full meshes of those drawn at a
    /// simpler copy whose cuts wanted finer clusters than their pages have
    /// last frame (or that have no page). A mesh drawn at its own level is
    /// in `uses` already.
    pub(super) fn add_meshes<'a>(
        &mut self,
        uses: &mut FrameUses<'a>,
        draws: &'a [Draw<'_>],
        frame: u64,
    ) -> Vec<Arc<dyn MeshSource>> {
        self.wanted_before = std::mem::take(&mut self.wanted);
        let mut made = 0;
        let mut seen: FxHashSet<u64> = FxHashSet::default();
        let mut pages = Vec::new();
        for draw in draws {
            let Shape::Mesh(source) = &draw.item.shape else {
                continue;
            };
            if source.clusters().is_none() || !seen.insert(source.key()) {
                continue;
            }
            let key = source.key();
            if !self.pages.contains_key(&key) && made < PAGES_A_FRAME {
                made += 1;
                let (page, depth) = match ClusterPage::of(source.as_ref()) {
                    Some((page, depth)) => (Some(page), depth),
                    None => (None, 0),
                };
                let page = page.map(|page| {
                    self.full_of_page.insert(page.key, key);
                    Arc::new(page) as Arc<dyn MeshSource>
                });
                self.pages.insert(
                    key,
                    Page {
                        source: page,
                        depth,
                        used: frame,
                    },
                );
            }
            let page = self.pages.get_mut(&key);
            let has_page = page.as_ref().is_some_and(|page| page.source.is_some());
            if let Some(page) = page {
                page.used = frame;
                pages.extend(page.source.clone());
            }
            if draw.lod.is_some() && (!has_page || self.wanted_before.contains(&key)) {
                uses.meshes.push(source);
            }
        }
        let full_of_page = &mut self.full_of_page;
        self.pages.retain(|_, page| {
            let kept = page.used + PAGE_KEPT_FRAMES >= frame;
            if !kept && let Some(source) = &page.source {
                full_of_page.remove(&source.key());
            }
            kept
        });
        pages
    }

    /// Where an item of the clustered mesh with key `full` draws its
    /// clusters from: its full mesh, while that's on the GPU with them,
    /// else its page, and the depth the clusters there start at.
    fn resident<'m>(
        &self,
        full: u64,
        gpu_mesh: &impl Fn(MeshKey) -> Option<&'m GpuMesh>,
    ) -> Option<(MeshKey, &'m GpuClusters, u32)> {
        let key = MeshKey::Custom(full);
        if let Some(clusters) = gpu_mesh(key).and_then(|mesh| mesh.clusters.as_ref()) {
            return Some((key, clusters, 0));
        }
        let page = self.pages.get(&full)?;
        let key = MeshKey::Custom(page.source.as_ref()?.key());
        let clusters = gpu_mesh(key)?.clusters.as_ref()?;
        Some((key, clusters, page.depth))
    }

    /// The mesh an item of the clustered mesh with key `full` is cast with
    /// in the shadow views ([`Self::resident`]).
    pub(super) fn resident_mesh<'m>(
        &self,
        full: MeshKey,
        gpu_mesh: impl Fn(MeshKey) -> Option<&'m GpuMesh>,
    ) -> Option<MeshKey> {
        let MeshKey::Custom(full) = full else {
            return None;
        };
        self.resident(full, &gpu_mesh).map(|(key, ..)| key)
    }

    /// The full mesh of `key` (its own key if it's no page), the depth
    /// its clusters start at (0 for a full mesh) and its page's depth.
    fn levels_of(&self, key: MeshKey) -> (u64, u32, Option<u32>) {
        let MeshKey::Custom(key) = key else {
            return (0, 0, None);
        };
        let (full, own_page) = match self.full_of_page.get(&key) {
            Some(&full) => (full, true),
            None => (key, false),
        };
        let page = self
            .pages
            .get(&full)
            .filter(|page| page.source.is_some())
            .map(|page| page.depth);
        let finest = if own_page { page.unwrap_or(0) } else { 0 };
        (full, finest, page)
    }

    /// Turns the camera's solid batches of clustered meshes `draws` draw
    /// into indirect draws of the clusters `view` needs of each item, the
    /// items whose clusters `frustum` sees, and gives each batch its
    /// [`Batch::virtual_draws`]. A batch drawn with a simpler copy is
    /// drawn with the full mesh in its place, once it's on the GPU
    /// (`gpu_mesh` has it with its clusters). `instances` are the frame's,
    /// as the batches count them.
    pub(super) fn plan<'m>(
        &mut self,
        (batches, instances): (&mut [Batch], &[Vec<InstanceRaw>]),
        draws: &[Draw<'_>],
        (view, frustum): (&CutView, &Frustum),
        culled: Option<Culled>,
        gpu_mesh: impl Fn(MeshKey) -> Option<&'m GpuMesh>,
    ) {
        self.skip();
        // Culled clusters each keep their own draw.
        self.culled = culled.filter(|_| self.culling.is_some());
        // The full mesh of each mesh a clustered item is drawn with.
        let mut full: FxHashMap<MeshKey, u64> = FxHashMap::default();
        let mut last = None;
        for draw in draws {
            let Shape::Mesh(source) = &draw.item.shape else {
                continue;
            };
            let drawn = draw.mesh();
            if last == Some(drawn) || source.clusters().is_none() {
                continue;
            }
            last = Some(drawn);
            full.insert(drawn, source.key());
        }
        if full.is_empty() {
            return;
        }
        let starts = piece_starts(instances);
        for batch in batches.iter_mut() {
            batch.virtual_draws = None;
            if batch.transparent || batch.prefilled || batch.shader.is_some() {
                continue;
            }
            let Some(&source) = full.get(&batch.mesh) else {
                continue;
            };
            let Some((key, clusters, _)) = self.resident(source, &gpu_mesh) else {
                continue;
            };
            let levels = self.levels_of(key);
            let first = self.args.len() as u32;
            let mut triangles = 0;
            for index in batch.instances.clone() {
                let Some(instance) = instance_at(instances, &starts, index) else {
                    continue;
                };
                self.counts.items += 1;
                if levels.1 > 0 {
                    self.counts.page_items += 1;
                }
                let mut spheres = std::mem::take(&mut self.spheres);
                let culled = self.culled.is_some().then_some(&mut spheres);
                triangles += self.add_item(
                    (clusters, levels),
                    (&instance.model, instance.sway),
                    (view, &|sphere| frustum.touches(sphere)),
                    (index, culled),
                );
                self.spheres = spheres;
            }
            self.adopted.insert(batch.mesh, key);
            batch.mesh = key;
            batch.virtual_draws = Some(VirtualDraws {
                args: first..self.args.len() as u32,
                triangles,
            });
        }
        self.counts.draws = self.args.len() as u32;
    }

    /// Forgets the last frame's draws, for a frame that draws no clusters
    /// (and before planning one that does).
    pub(super) fn skip(&mut self) {
        self.culled = None;
        self.spheres.clear();
        self.args.clear();
        self.adopted.clear();
        self.motion.clear();
        self.shadows.clear();
        self.counts = VirtualCounts::default();
    }

    /// Adds the draws of the clusters `view` needs of an item placed by
    /// `model` (and swaying by `sway`, as `InstanceRaw::sway`), drawn as
    /// `instance`, and returns their triangles.
    /// With `spheres`, each cluster is a draw of its own, and its sphere
    /// goes there.
    ///
    /// `levels` are [`Self::levels_of`] `clusters`' mesh: a page's cut is
    /// held at its finest depth, and a cut that wants finer clusters than
    /// the page has asks for the full mesh ([`Self::add_meshes`]).
    fn add_item(
        &mut self,
        (clusters, (full, finest, page)): (&GpuClusters, (u64, u32, Option<u32>)),
        (model, sway): (&[[f32; 4]; 4], [f32; 4]),
        (view, visible): (&CutView, &dyn Fn(Sphere) -> bool),
        (instance, spheres): (u32, Option<&mut Vec<[f32; 4]>>),
    ) -> u64 {
        let transform = Mat4::from_cols_array_2d(model);
        // A swaying item's corners move off its clusters' spheres: all of
        // them are in view if it is.
        let swaying = sway[2] != 0.0;
        self.cut.clear();
        let held_back = clusters.mesh.cut_in_view_down_to(
            &clusters.ranges,
            (view, &transform),
            |center: Vec3, radius| swaying || visible((center, radius)),
            finest,
            &mut self.cut,
        );
        let mesh = &clusters.mesh;
        let finer_than_page = |page: u32| {
            self.cut.iter().any(|&index| {
                mesh.groups[mesh.clusters[index as usize].group as usize].depth < page
            })
        };
        if held_back || page.is_some_and(|page| finest == 0 && finer_than_page(page)) {
            self.wanted.insert(full);
        }
        self.counts.clusters += self.cut.len() as u32;
        if let Some(spheres) = spheres {
            // One draw a cluster, each with its sphere for the culling.
            let scale = transform
                .x_axis
                .truncate()
                .length()
                .max(transform.y_axis.truncate().length())
                .max(transform.z_axis.truncate().length());
            let mut triangles = 0;
            for &index in &self.cut {
                let cluster = &clusters.mesh.clusters[index as usize];
                let [x, y, z, radius] = cluster.bounds;
                let centre = transform.transform_point3(Vec3::new(x, y, z));
                spheres.push([centre.x, centre.y, centre.z, radius * scale]);
                self.args.push(DrawIndexedIndirectArgs {
                    index_count: cluster.triangle_count * 3,
                    instance_count: 1,
                    first_index: cluster.first_index,
                    base_vertex: 0,
                    first_instance: instance,
                });
                triangles += u64::from(cluster.triangle_count);
            }
            return triangles;
        }
        add_runs(&clusters.mesh, &mut self.cut, instance, &mut self.args)
    }

    /// Plans the motion pass's draws of the moving items whose batches
    /// [`Self::plan`] drew as clusters, as the prepass draws them: the
    /// pass keeps only what lies on the prepass's depth.
    pub(super) fn plan_motion<'m>(
        &mut self,
        moved: &Moved,
        (view, frustum): (&CutView, &Frustum),
        gpu_mesh: impl Fn(MeshKey) -> Option<&'m GpuMesh>,
    ) {
        if self.adopted.is_empty() {
            return;
        }
        let mut start = 0;
        while start < moved.instances.len() {
            let mesh = moved.instances[start].0;
            let end = start
                + moved.instances[start..]
                    .iter()
                    .take_while(|(other, _)| *other == mesh)
                    .count();
            let full = self.adopted.get(&mesh).copied();
            if let Some((key, clusters)) = full.and_then(|key| {
                let clusters = gpu_mesh(key)?.clusters.as_ref()?;
                Some((key, clusters))
            }) {
                let (first, counted) = (self.args.len() as u32, self.counts.clusters);
                let levels = self.levels_of(key);
                for (at, (_, instance)) in moved.instances[start..end].iter().enumerate() {
                    let index = (start + at) as u32;
                    self.add_item(
                        (clusters, levels),
                        (&instance.model, instance.sway),
                        (view, &|sphere| frustum.touches(sphere)),
                        (index, None),
                    );
                }
                // The prepass's count has them already.
                self.counts.clusters = counted;
                let args = first..self.args.len() as u32;
                self.motion.push((start as u32, args, key));
            }
            start = end;
        }
    }

    /// Plans each shadow view's draws of its whole casters whose mesh is
    /// on the GPU with clusters (`casters_in_views` gave them their full
    /// mesh): each caster's own cut for `views`' [`CutView`], the clusters
    /// the view sees. `casters` are the views' casters and their groups as
    /// the frame draws them, in the same order as `views`.
    pub(super) fn plan_shadows<'m>(
        &mut self,
        views: &[(&ShadowView, CutView)],
        (casters, by_view): (&[ViewCasters], &[CastersByView]),
        gpu_mesh: impl Fn(MeshKey) -> Option<&'m GpuMesh>,
    ) {
        self.shadows.clear();
        let counted = self.counts.clusters;
        for (((view, cut), casters), (groups, _, _)) in views.iter().zip(casters).zip(by_view) {
            let starts = piece_starts(&casters.instances);
            for ((own, relative), ((mesh, cut_out), drawn)) in casters.groups.iter().zip(groups) {
                let Some(clusters) = cut_out
                    .is_none()
                    .then(|| gpu_mesh(*mesh)?.clusters.as_ref())
                    .flatten()
                else {
                    continue;
                };
                debug_assert_eq!(own.0, *mesh);
                let levels = self.levels_of(*mesh);
                let first = self.args.len() as u32;
                let mut triangles = 0;
                for (at, index) in relative.clone().enumerate() {
                    let Some(instance) = instance_at(&casters.instances, &starts, index) else {
                        continue;
                    };
                    triangles += self.add_item(
                        (clusters, levels),
                        (&instance.model, instance.sway),
                        (cut, &|sphere| view.touches(sphere)),
                        (drawn.start + at as u32, None),
                    );
                }
                let args = first..self.args.len() as u32;
                self.shadows
                    .insert(drawn.start, VirtualDraws { args, triangles });
            }
        }
        self.counts.shadow_clusters = self.counts.clusters - counted;
        self.counts.clusters = counted;
    }

    /// The draws of a shadow view's group of casters drawn as clusters,
    /// by its first instance ([`Self::plan_shadows`]).
    pub(super) fn shadow_draws(&self, first: u32) -> Option<&VirtualDraws> {
        self.shadows.get(&first)
    }

    /// The mesh to bind for the motion pass's run of `mesh` from motion
    /// instance `first`, and its clusters' draws if it's drawn as them.
    pub(super) fn motion_run(&self, mesh: MeshKey, first: u32) -> (MeshKey, Option<Range<u32>>) {
        match self
            .motion
            .binary_search_by_key(&first, |(start, _, _)| *start)
        {
            Ok(at) => {
                let (_, args, key) = &self.motion[at];
                (*key, Some(args.clone()))
            }
            Err(_) => (mesh, None),
        }
    }

    /// Writes the frame's indirect draws to the GPU, growing their buffer
    /// when they don't fit.
    pub(super) fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.args.is_empty() {
            return;
        }
        let bytes = self.args.len() as u64 * ARGS_BYTES;
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < bytes)
        {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cluster draws"),
                size: bytes.next_power_of_two().max(256 * ARGS_BYTES),
                usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        if let Some(buffer) = &self.buffer {
            let words: Vec<u8> = self
                .args
                .iter()
                .flat_map(|args| args.as_bytes().iter().copied())
                .collect();
            queue.write_buffer(buffer, 0, &words);
        }
        if let (Some(culled), Some(culling)) = (self.culled, &mut self.culling) {
            // The camera's draws, before the motion pass's.
            let camera = self.counts.draws as usize;
            culling.prepare(
                (device, queue),
                (&self.args[..camera], &self.spheres),
                culled.camera,
                (culled.depth_size, culled.frame),
            );
        }
    }

    /// Phase 1 of the culling, before the prepass (`cluster_culling.rs`).
    pub(super) fn cull_first(&self, encoder: &mut wgpu::CommandEncoder) {
        if let (Some(_), Some(culling)) = (self.culled, &self.culling) {
            culling.cull_first(encoder);
        }
    }

    /// Phase 2, once the prepass has drawn phase 1's clusters into
    /// `depth`. True if a second prepass is to draw what it adds.
    pub(super) fn cull_second(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
    ) -> bool {
        match (self.culled, &mut self.culling) {
            (Some(culled), Some(culling)) if !self.args.is_empty() => {
                culling.cull_second(device, encoder, (depth, culled.frame));
                true
            }
            _ => false,
        }
    }

    /// Draws `batch`, bound with `mesh`: its clusters, when it has any
    /// ([`Batch::virtual_draws`]), or else all `indices` of its mesh.
    /// In the second prepass (`Drawn::SecondPrepass`), only a batch of
    /// clusters draws anything.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        (batch, drawn): (&Batch, Drawn),
        mesh: &GpuMesh,
        indices: u32,
    ) {
        let Some(draws) = &batch.virtual_draws else {
            if drawn != Drawn::SecondPrepass {
                pass.draw_indexed(0..indices, 0, batch.instances.clone());
            }
            return;
        };
        let culling = self.culling.as_ref().filter(|_| self.culled.is_some());
        let (first, second) = match culling {
            None if drawn == Drawn::SecondPrepass => return,
            None => (self.buffer.as_ref(), None),
            Some(culling) => match drawn {
                Drawn::Prepass => (culling.first(), None),
                Drawn::SecondPrepass => (culling.second(), None),
                Drawn::Scene => (culling.first(), culling.second()),
            },
        };
        for buffer in [first, second].into_iter().flatten() {
            self.draw_from(pass, mesh, buffer, draws.args.clone());
        }
    }

    /// Draws `args` of `buffer`, `mesh`'s clusters' draws.
    fn draw_from(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &GpuMesh,
        buffer: &wgpu::Buffer,
        args: Range<u32>,
    ) {
        // A cut that left every cluster out draws nothing.
        let Some(gpu) = mesh.clusters.as_ref().filter(|_| !args.is_empty()) else {
            return;
        };
        pass.set_index_buffer(gpu.indices.slice(..), gpu.format);
        pass.multi_draw_indexed_indirect(
            buffer,
            u64::from(args.start) * ARGS_BYTES,
            args.end - args.start,
        );
        // Back to the mesh's own, which the next draw may count on.
        pass.set_index_buffer(mesh.indices.slice(..), mesh.index_format);
    }

    /// Draws `instances` of `mesh`, bound: the indirect draws `clusters`
    /// of its clusters, or else its first `indices` indices.
    pub(super) fn draw_with(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        mesh: &GpuMesh,
        (clusters, instances, indices): (Option<Range<u32>>, Range<u32>, u32),
    ) {
        match (clusters, &self.buffer) {
            (Some(args), Some(buffer)) => self.draw_from(pass, mesh, buffer, args),
            (Some(_), None) => {}
            (None, _) => pass.draw_indexed(0..indices, 0, instances),
        }
    }
}

/// Where each piece of `instances` starts among them all.
fn piece_starts(instances: &[Vec<InstanceRaw>]) -> Vec<u32> {
    let mut start = 0;
    instances
        .iter()
        .map(|piece| {
            let at = start;
            start += piece.len() as u32;
            at
        })
        .collect()
}

/// The instance at `index` among all of `instances`' pieces.
fn instance_at<'a>(
    instances: &'a [Vec<InstanceRaw>],
    starts: &[u32],
    index: u32,
) -> Option<&'a InstanceRaw> {
    let piece = starts
        .partition_point(|&start| start <= index)
        .checked_sub(1)?;
    instances[piece].get((index - starts[piece]) as usize)
}

/// Adds the draws of `cut`'s clusters of `mesh` for instance `instance` to
/// `args`, a run of clusters one after another in the index buffer as one
/// draw, and returns the triangles they draw. Sorts `cut`.
fn add_runs(
    mesh: &ClusterMesh,
    cut: &mut [u32],
    instance: u32,
    args: &mut Vec<DrawIndexedIndirectArgs>,
) -> u64 {
    cut.sort_unstable();
    let mut triangles = 0;
    let mut run: Option<DrawIndexedIndirectArgs> = None;
    for &index in cut.iter() {
        let cluster = &mesh.clusters[index as usize];
        let count = cluster.triangle_count * 3;
        triangles += u64::from(cluster.triangle_count);
        match &mut run {
            Some(args) if args.first_index + args.index_count == cluster.first_index => {
                args.index_count += count;
            }
            _ => {
                args.extend(run.take());
                run = Some(DrawIndexedIndirectArgs {
                    index_count: count,
                    instance_count: 1,
                    first_index: cluster.first_index,
                    base_vertex: 0,
                    first_instance: instance,
                });
            }
        }
    }
    args.extend(run);
    triangles
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clusters::{Cluster, ClusterGroup, ErrorSphere, ORIGINAL};
    use bytemuck::Zeroable;

    fn cluster(first_index: u32, triangle_count: u32) -> Cluster {
        Cluster {
            first_index,
            triangle_count,
            vertex_count: 3,
            group: 0,
            refined: ORIGINAL,
            bounds: [0.0; 4],
        }
    }

    #[test]
    fn clusters_one_after_another_are_one_draw() {
        let mesh = ClusterMesh {
            clusters: vec![cluster(0, 2), cluster(6, 1), cluster(9, 4), cluster(30, 1)],
            groups: vec![ClusterGroup {
                depth: 0,
                simplified: ErrorSphere {
                    center: [0.0; 3],
                    radius: 1.0,
                    error: f32::MAX,
                },
            }],
            nodes: Vec::new(),
            indices: vec![0; 33],
            levels: 1,
            vertex_count: 3,
        };
        let mut args = Vec::new();
        // Out of order, with a gap between the third and the fourth.
        let triangles = add_runs(&mesh, &mut [3, 0, 2, 1], 7, &mut args);
        assert_eq!(triangles, 8);
        let runs: Vec<_> = args
            .iter()
            .map(|args| (args.first_index, args.index_count, args.first_instance))
            .collect();
        assert_eq!(runs, [(0, 21, 7), (30, 3, 7)]);
    }

    #[test]
    fn an_instance_is_found_among_the_pieces() {
        let piece = |count| vec![InstanceRaw::zeroed(); count];
        let instances = [piece(2), piece(0), piece(3)];
        let starts = piece_starts(&instances);
        assert_eq!(starts, [0, 2, 2]);
        assert!(instance_at(&instances, &starts, 4).is_some());
        assert!(instance_at(&instances, &starts, 5).is_none());
        for index in 0..5 {
            assert!(instance_at(&instances, &starts, index).is_some(), "{index}");
        }
    }

    #[test]
    fn a_shadow_view_is_seen_as_its_box_or_from_its_eye() {
        let eye = Vec3::new(1.0, 2.0, 3.0);
        let view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(1.0, 0.0, -4.0), Vec3::Y);
        // The sun's cascade: a box 10 high.
        let cascade =
            glam::camera::rh::proj::directx::orthographic(-10.0, 10.0, -5.0, 5.0, 0.0, 100.0)
                * view;
        let cut = shadow_cut_view(cascade, 2048);
        let CutProjection::Orthographic { height } = cut.projection else {
            panic!("a box: {:?}", cut.projection);
        };
        assert!((height - 10.0).abs() < 1e-4, "{height}");
        assert_eq!(cut.height_pixels, 2048.0);
        // A point light's face: 90 degrees from its eye.
        let face = glam::camera::rh::proj::directx::perspective(
            std::f32::consts::FRAC_PI_2,
            1.0,
            0.1,
            50.0,
        ) * view;
        let cut = shadow_cut_view(face, 512);
        let CutProjection::Perspective { cot_half_fov, .. } = cut.projection else {
            panic!("a perspective view: {:?}", cut.projection);
        };
        assert!((cot_half_fov - 1.0).abs() < 1e-4, "{cot_half_fov}");
        assert!(cut.eye.distance(eye) < 1e-3, "{}", cut.eye);
    }
}
