//! Still items of the ray traced scene grouped into shared BLASes
//! (`docs/rendering/ray-tracing.md`).
//!
//! A meadow is a hundred thousand small plants, and as one TLAS instance
//! each it cost Overgrown Street about 25 ms of the frame's thread a frame
//! (the slots, the instances, then wgpu's encoding and submit, which walk
//! every instance). Small still items are grouped instead by the square of
//! ground they stand on ([`group_cell`]), each group one
//! BLAS whose geometries are its items' own meshes placed by a transform
//! (`BlasTriangleGeometry::transform_buffer`), and one TLAS instance. A
//! hit's slot is still its instance's first one plus the geometry hit, as
//! for bent plants, so every slot table reads the same.
//!
//! - Only items of at most [`GROUPED_TRIANGLES`] triangles: a group holds
//!   its own copy of its items' triangles (instancing doesn't), so the
//!   trees, whose triangles are most of a forest's, keep their instances.
//! - A group's BLAS is built when its items change (an item comes, goes,
//!   changes its level of detail or moves) and kept while they don't, up
//!   to [`GROUP_TRIANGLES_PER_FRAME`] triangles of groups built a frame,
//!   nearest first. A group waiting for its turn traces its items as
//!   instances of their own, so the picture never waits.
//! - A group's BLAS is compacted once built, as a mesh's is (`Compaction`).

use std::hash::{Hash, Hasher};

use rustc_hash::{FxHashMap, FxHasher};

use glam::{Mat4, Vec3};

use super::ray_tracing::Compaction;
use super::{GpuMesh, MeshKey};

/// Items with at most this many triangles are grouped.
pub(super) const GROUPED_TRIANGLES: u32 = 256;

/// The most triangles built into groups' BLASes in one frame: about 2.6 ms
/// of the GPU on an RX 9070 XT (2.6 ms a million,
/// `docs/research/hardware-ray-tracing.md`).
pub(super) const GROUP_TRIANGLES_PER_FRAME: u64 = 1_000_000;

/// Fewer items than this are left as instances of their own: a BLAS for
/// two or three saves little.
pub(super) const MIN_GROUP: usize = 4;

/// A group no frame has used for this many frames is freed.
const FORGET_AFTER: u64 = 120;

/// Which group: whether its items are cut-outs (their triangles aren't
/// opaque to rays), their TLAS mask, and whether their meshes' indices are
/// 32 bits wide (what one TLAS instance's items must share), then the
/// square of ground they stand on.
pub(super) type GroupKey = (bool, u8, bool, [i32; 3]);

/// The square of ground a still item at `position` is grouped by, seen
/// from `camera`: `[exponent, x, z]`, a square `2^exponent` units wide, the
/// largest whose centre is at least its own width away across the ground
/// (8 units at least), so squares grow with their distance as a bundle's
/// do ([`super::ray_sway::bundle_cell`]). The square is chosen by its own
/// centre, not by each item's distance, so every item in it agrees: as the
/// camera moves a group changes only when its whole square is split or
/// merged, not each time one of its items crosses a distance (R9: the
/// Homestead tour built 12 groups again a frame, 1.55 ms of the GPU).
/// `AXCENITY_RAY_GROUPS_BY_ITEM` groups by each item's distance as before,
/// to compare.
pub(super) fn group_cell(position: Vec3, camera: Vec3) -> [i32; 3] {
    let across = |x: f32, z: f32| (x - camera.x).hypot(z - camera.z);
    // No square wider than four times the item's own distance can be far
    // enough (its centre is within 0.96 of its width), so start there.
    let near = across(position.x, position.z);
    let mut exponent = (near.max(1.0).log2().floor() as i32 + 2).clamp(3, 20);
    loop {
        let side = 2.0_f32.powi(exponent);
        let (x, z) = ((position.x / side).floor(), (position.z / side).floor());
        if exponent == 3 || across((x + 0.5) * side, (z + 0.5) * side) >= side {
            return [exponent, x as i32, z as i32];
        }
        exponent -= 1;
    }
}

/// Whether still items are grouped by each one's own distance, as before
/// [`group_cell`] (`AXCENITY_RAY_GROUPS_BY_ITEM`, a measuring switch).
pub(super) fn grouped_by_item() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AXCENITY_RAY_GROUPS_BY_ITEM").is_some())
}

/// The bytes of one item's transform, the rows of a 3 by 4 matrix.
const TRANSFORM_BYTES: u64 = 48;

/// One item of a group: its mesh, whether it's a cut-out, and the rows of
/// its 3 by 4 transform.
pub(super) type Member<'a> = (&'a GpuMesh, bool, [f32; 12]);

struct Group {
    blas: wgpu::Blas,
    /// Each item's size, in geometry order.
    sizes: Vec<wgpu::BlasTriangleGeometrySizeDescriptor>,
    /// Each item's transform, in geometry order.
    transforms: wgpu::Buffer,
    /// Of the items it was made for ([`fingerprint`]).
    fingerprint: u64,
    last_used: u64,
    /// Traced this frame.
    used: bool,
    /// Built this frame: its build goes with the frame's.
    building: bool,
    triangles: u64,
    /// How far it is in being compacted.
    compaction: Compaction,
}

/// The ray traced scene's groups of still items.
#[derive(Default)]
pub(super) struct StillGroups {
    groups: FxHashMap<GroupKey, Group>,
    /// Whether groups' BLASes are compacted once built (`Compaction`).
    compacts: bool,
}

/// What one item adds to its group's fingerprint: its mesh (and the
/// mesh's version), whether it's a cut-out, and where it stands.
pub(super) fn item_print(mesh: MeshKey, gpu: &GpuMesh, cut_out: bool, transform: &Mat4) -> u64 {
    let mut hasher = FxHasher::default();
    mesh.hash(&mut hasher);
    gpu.version.hash(&mut hasher);
    cut_out.hash(&mut hasher);
    let words: &[u64; 8] = bytemuck::cast_ref(transform.as_ref());
    words.hash(&mut hasher);
    hasher.finish()
}

/// A group's fingerprint so far (`print`) with one more item's
/// ([`item_print`]): its items' prints in order, so the same items in
/// another order are another group.
pub(super) fn fold_print(print: u64, item: u64) -> u64 {
    print.rotate_left(5).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ item
}

impl StillGroups {
    pub(super) fn new(compacts: bool) -> Self {
        Self {
            groups: FxHashMap::default(),
            compacts,
        }
    }

    /// Starts a frame: no group is traced yet.
    pub(super) fn begin(&mut self) {
        for group in self.groups.values_mut() {
            group.used = false;
            group.building = false;
        }
    }

    /// Traces group `key` this frame as it was made, if it was made for
    /// `count` items whose fingerprint is `print`. Returns whether it was.
    pub(super) fn keep(
        &mut self,
        key: &GroupKey,
        (count, print): (usize, u64),
        frame: u64,
    ) -> bool {
        let Some(group) = self.groups.get_mut(key) else {
            return false;
        };
        if group.fingerprint != print || group.sizes.len() != count {
            return false;
        }
        group.used = true;
        group.last_used = frame;
        true
    }

    /// Makes group `key` for `members` (whose fingerprint is `print`) and
    /// builds it this frame, if `budget` (triangles still to build this
    /// frame) allows. Returns whether it's traced this frame; if not, its
    /// items are to be traced on their own.
    pub(super) fn build(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        key: GroupKey,
        (members, print): (&[Member<'_>], u64),
        budget: &mut u64,
        frame: u64,
    ) -> bool {
        let triangles: u64 = members
            .iter()
            .map(|(gpu, _, _)| u64::from(gpu.index_count / 3))
            .sum();
        if triangles > *budget {
            return false;
        }
        *budget -= triangles;
        let sizes: Vec<_> = members
            .iter()
            .map(|(gpu, cut_out, _)| super::ray_tracing::size_of_mesh(gpu, *cut_out))
            .collect();
        let mut flags = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE
            | wgpu::AccelerationStructureFlags::USE_TRANSFORM;
        if self.compacts {
            flags |= wgpu::AccelerationStructureFlags::ALLOW_COMPACTION;
        }
        let blas = device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some("still group BLAS"),
                flags,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles {
                descriptors: sizes.clone(),
            },
        );
        let rows: Vec<[f32; 12]> = members.iter().map(|(_, _, rows)| *rows).collect();
        let transforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("still group transforms"),
            size: members.len() as u64 * TRANSFORM_BYTES,
            usage: super::ray_tracing::blas_input(device) | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&transforms, 0, bytemuck::cast_slice(&rows));
        self.groups.insert(
            key,
            Group {
                blas,
                sizes,
                transforms,
                fingerprint: print,
                last_used: frame,
                used: true,
                building: true,
                triangles,
                compaction: if self.compacts {
                    Compaction::Built(frame)
                } else {
                    Compaction::No
                },
            },
        );
        true
    }

    /// Moves each group's compaction on (`Compaction::advance`) within
    /// `budget` (triangles). Returns how many were swapped for their
    /// compacted copy: the TLAS must be built again for them, though rays
    /// find the same.
    pub(super) fn compact(&mut self, at: (&wgpu::Queue, u64), budget: &mut u64) -> u32 {
        let mut swapped = 0;
        for group in self.groups.values_mut() {
            if group.compaction.pending()
                && group
                    .compaction
                    .advance(&mut group.blas, group.triangles, at, budget)
            {
                swapped += 1;
            }
        }
        swapped
    }

    /// The BLAS of group `key`, if it's traced this frame.
    pub(super) fn blas(&self, key: &GroupKey) -> Option<&wgpu::Blas> {
        let group = self.groups.get(key)?;
        group.used.then_some(&group.blas)
    }

    /// Whether group `key` is built this frame.
    pub(super) fn building(&self, key: &GroupKey) -> bool {
        self.groups.get(key).is_some_and(|group| group.building)
    }

    /// Whether any group was built this frame.
    pub(super) fn any_building(&self) -> bool {
        self.groups.values().any(|group| group.building)
    }

    /// What builds group `key`'s BLAS this frame from its items' meshes
    /// (`meshes`, in its geometries' order), or `None` if it's kept from an
    /// earlier frame.
    pub(super) fn entry<'a>(
        &'a self,
        key: &GroupKey,
        meshes: &[&'a GpuMesh],
    ) -> Option<wgpu::BlasBuildEntry<'a>> {
        let group = self.groups.get(key)?;
        // A geometry left out would move the ones after it to other slots.
        if !group.building || group.sizes.len() != meshes.len() {
            return None;
        }
        let geometries = group
            .sizes
            .iter()
            .zip(meshes)
            .enumerate()
            .map(|(at, (size, gpu))| wgpu::BlasTriangleGeometry {
                size,
                // `Vertex::position` comes first in each corner.
                vertex_buffer: &gpu.vertices,
                first_vertex: 0,
                vertex_stride: size_of::<crate::mesh::Vertex>() as u64,
                index_buffer: Some(&gpu.indices),
                first_index: Some(0),
                transform_buffer: Some(&group.transforms),
                transform_buffer_offset: Some(at as u64 * TRANSFORM_BYTES),
            })
            .collect();
        Some(wgpu::BlasBuildEntry {
            blas: &group.blas,
            geometry: wgpu::BlasGeometries::TriangleGeometries(geometries),
        })
    }

    /// Frees the groups no frame has traced for a while.
    pub(super) fn forget_unused(&mut self, frame: u64) {
        self.groups
            .retain(|_, group| frame.saturating_sub(group.last_used) < FORGET_AFTER);
    }

    /// How many groups are traced this frame, how many were built, and
    /// how many of those traced are compacted.
    pub(super) fn counts(&self) -> (u32, u32, u32) {
        let used = self.groups.values().filter(|group| group.used).count() as u32;
        let built = self.groups.values().filter(|group| group.building).count() as u32;
        let compacted = self
            .groups
            .values()
            .filter(|group| group.used && group.compaction == Compaction::Done)
            .count() as u32;
        (used, built, compacted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::ray_sway::bundle_cell;

    /// Items a unit and a half apart over a 300-unit square, as a field
    /// of small plants.
    fn field() -> Vec<Vec3> {
        let mut items = Vec::new();
        for i in 0..200 {
            for j in 0..200 {
                items.push(Vec3::new(
                    i as f32 * 1.5 - 150.0,
                    0.0,
                    j as f32 * 1.5 - 150.0,
                ));
            }
        }
        items
    }

    /// How many squares' items change between frames as the camera flies
    /// 0.5 units a frame across the field (every such square's group is
    /// built again), with `cell` choosing each item's square.
    fn squares_changed(cell: impl Fn(Vec3, Vec3) -> [i32; 3]) -> (usize, usize) {
        let items = field();
        let squares = |camera: Vec3| {
            let mut squares: FxHashMap<[i32; 3], Vec<usize>> = FxHashMap::default();
            for (index, &item) in items.iter().enumerate() {
                squares.entry(cell(item, camera)).or_default().push(index);
            }
            squares
        };
        let at = |frame: usize| Vec3::new(-100.0 + frame as f32 * 0.5, 3.0, 10.0);
        let mut before = squares(at(0));
        let mut changed = 0;
        for frame in 1..=240 {
            let now = squares(at(frame));
            changed += now
                .iter()
                .filter(|(square, items)| before.get(*square) != Some(*items))
                .count();
            before = now;
        }
        (changed, before.len())
    }

    #[test]
    fn a_square_is_chosen_by_itself_so_its_items_agree() {
        let camera = Vec3::new(3.0, 5.0, -2.0);
        for item in field() {
            let [exponent, x, z] = group_cell(item, camera);
            let side = 2.0_f32.powi(exponent);
            // Every item standing in the chosen square chooses it too.
            for (dx, dz) in [(0.01, 0.01), (0.99, 0.01), (0.01, 0.99), (0.99, 0.99)] {
                let other = Vec3::new((x as f32 + dx) * side, 0.0, (z as f32 + dz) * side);
                assert_eq!(group_cell(other, camera), [exponent, x, z], "{item}");
            }
            // Squares grow with their distance: at least 8 units, and never
            // wider than their centre is far (but at the smallest).
            let centre = Vec3::new((x as f32 + 0.5) * side, 0.0, (z as f32 + 0.5) * side);
            let far = (centre.x - camera.x).hypot(centre.z - camera.z);
            assert!(exponent >= 3);
            assert!(exponent == 3 || far >= side, "{item}: {side} at {far}");
            assert!(far < 2.0 * side + side, "{item}: {side} at {far}");
        }
    }

    #[test]
    fn flying_over_a_field_rebuilds_far_fewer_squares_than_by_each_item() {
        let (by_square, squares) = squares_changed(group_cell);
        let (by_item, item_squares) =
            squares_changed(|item, camera| bundle_cell(item, item.distance(camera)));
        eprintln!(
            "squares changed in 240 frames: by square {by_square} of {squares}, by item {by_item} of {item_squares}"
        );
        assert!(
            by_square * 4 < by_item,
            "by square {by_square}, by item {by_item}"
        );
    }
}
