//! The texture levels a frame can't sample (video memory pass, 2026-11-29).
//!
//! The GPU reads a texture at the mip level its pixel's footprint asks
//! for: a texture a far item shows is never read at its largest levels.
//! So each surface texture keeps only the levels some view of it can use,
//! and gets the rest back, uploaded again, as soon as a view needs them.
//! A still picture is the same pixel for pixel: the levels left out are
//! ones no pixel reads.
//!
//! How fine a level a pixel can read is bounded from below, for each item:
//! its nearest point to the camera (its bounding sphere's), a pixel's width
//! there (the view's angle per pixel), and the fewest texture coordinates
//! a stud of the mesh spans in any direction (`MeshFootprint::density`;
//! the finest ten-thousandth of its surface left out, for the slivers a
//! simplified copy leaves, which cover next to no pixels). A
//! slanted surface only stretches a pixel's footprint, which reads a
//! coarser level, and anisotropic filtering (at most 16 samples) reads no
//! finer than the footprint's long side over 16. One level more than that
//! bound is kept (`MARGIN`), so the hardware's rounding and an approaching
//! camera never reach a level that isn't there.
//!
//! A cut-out's alpha is read by the shadow maps too, whose texels can be
//! finer than the camera's pixels where they are: the texture holding it
//! is sized for the finest of the sun's cascades and for each shadowing
//! lamp within reach as well.
//!
//! Only plain cases are sized: imported meshes with their own texture
//! coordinates, standing or swaying, in Standard or Unlit shading. Every
//! other use of a texture (parts, skinned and other shading models whose
//! shaders read set levels or a texture's size, surface shaders, sprites,
//! particles, decals, water and terrain) keeps all of it.
//! `AXCENITY_ALL_TEXTURE_LEVELS` keeps every level of every texture, to
//! compare.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

use glam::{Mat4, Vec2, Vec3};
use rustc_hash::FxHashMap;

use crate::draw_list::{DrawItem, DrawList, MeshSource, Shading, Shape, TextureSource};

use super::lighting::material_textures;
use super::{MATERIAL_TEXTURES, Texels};

/// Levels kept past the finest one a view can read.
pub(super) const MARGIN: i32 = 1;

/// Frames a texture's coarser need has to last before its levels go, so a
/// camera moving back and forth doesn't upload them again and again.
pub(super) const HOLD_FRAMES: u64 = 90;

/// Frames a pass over the list is spread over: each frame looks at the
/// next eighth of its items, so a pass ends every 8 frames and no frame
/// pays for a whole one (116,000 items take about 5 ms).
const SLICES: u64 = 8;

/// How far the camera may move, in studs, and by how much it may zoom
/// since a pass began, before the next frame looks at the whole list at
/// once instead (a teleport or a scope).
const JUMP: f32 = 16.0;
const JUMP_ZOOM: f32 = 1.5;

/// Passes a mesh's footprint is kept for after the last one that saw it.
const FORGET_MESHES_AFTER: u64 = 256;

/// The most samples anisotropic filtering takes along a footprint.
const MAX_ANISOTROPY: f32 = 16.0;

/// Whether every texture keeps every level (`AXCENITY_ALL_TEXTURE_LEVELS`).
pub(super) fn all_levels_asked() -> bool {
    static ASKED: OnceLock<bool> = OnceLock::new();
    *ASKED.get_or_init(|| std::env::var_os("AXCENITY_ALL_TEXTURE_LEVELS").is_some())
}

/// What a mesh's shape says about how finely its textures are read: the
/// sphere around its corners, and the fewest texture coordinates one unit
/// of it spans in any direction across any of its triangles (0: some
/// triangle is read at a single point or the mesh has no coordinates, so
/// its textures keep every level).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MeshFootprint {
    pub(super) center: Vec3,
    pub(super) radius: f32,
    pub(super) density: f32,
}

/// `mesh`'s footprint, over its simpler copies too (a level of detail's
/// triangles can be read more finely than the full mesh's).
pub(super) fn footprint(mesh: &dyn MeshSource) -> MeshFootprint {
    let positions = mesh.positions();
    let (low, high) = positions.iter().fold(
        (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
        |(low, high), &p| (low.min(Vec3::from(p)), high.max(Vec3::from(p))),
    );
    let center = if positions.is_empty() {
        Vec3::ZERO
    } else {
        (low + high) * 0.5
    };
    let radius = positions
        .iter()
        .map(|&p| (Vec3::from(p) - center).length())
        .fold(0.0_f32, f32::max);
    let mut density = density(mesh);
    for level in 1..=mesh.lod_count() {
        if let Some(lod) = mesh.lod(level) {
            density = density.min(self::density(lod.as_ref()));
        }
    }
    MeshFootprint {
        center,
        radius,
        density,
    }
}

/// The share of a mesh's surface whose triangles may read finer than its
/// density says: slivers a simplified copy leaves (three corners in a
/// line, their texture coordinates too) would otherwise ask for the whole
/// texture, though they cover next to no pixels.
const SLIVER_SHARE: f32 = 1e-4;

/// The fewest texture coordinates a unit of `mesh` spans, over its
/// triangles (see [`triangle_density`]) but for the finest
/// [`SLIVER_SHARE`] of its surface; 0 when it has no coordinates.
fn density(mesh: &dyn MeshSource) -> f32 {
    let (positions, uvs, indices) = (mesh.positions(), mesh.uvs(), mesh.indices());
    if uvs.len() != positions.len() || indices.is_empty() {
        return 0.0;
    }
    // Each triangle's density and area.
    let mut triangles = Vec::with_capacity(indices.len() / 3);
    for triangle in indices.chunks_exact(3) {
        let at = |corner: usize| triangle[corner] as usize;
        if (0..3).any(|corner| at(corner) >= positions.len()) {
            return 0.0;
        }
        let corners = [0, 1, 2].map(|corner| Vec3::from(positions[at(corner)]));
        let coordinates = [0, 1, 2].map(|corner| Vec2::from(uvs[at(corner)]));
        if let Some(density) = triangle_density(corners, coordinates) {
            let area = (corners[1] - corners[0])
                .cross(corners[2] - corners[0])
                .length();
            triangles.push((density, area));
        }
    }
    triangles.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let total: f32 = triangles.iter().map(|&(_, area)| area).sum();
    let mut finer = 0.0;
    triangles
        .iter()
        .find(|&&(_, area)| {
            finer += area;
            finer > total * SLIVER_SHARE
        })
        .or(triangles.first())
        .map_or(0.0, |&(density, _)| density)
}

/// The fewest texture coordinates a unit step across this triangle can
/// move, as far as the GPU's level choice goes: the smaller of the two
/// ways texture coordinates stretch across it, or the larger over the
/// anisotropic samples, whichever is more. `None` for a triangle with no
/// area, which isn't drawn, or one whose corners share one texture
/// coordinate, which is read at a single point (its colour hardly changes
/// from one level to the next).
pub(super) fn triangle_density(corners: [Vec3; 3], coordinates: [Vec2; 3]) -> Option<f32> {
    let (e1, e2) = (corners[1] - corners[0], corners[2] - corners[0]);
    let normal = e1.cross(e2);
    let (length, area) = (e1.length(), normal.length());
    if length <= f32::EPSILON || area <= 1e-12 {
        return None;
    }
    // The triangle in its own plane: e1 along x.
    let x = e1 / length;
    let y = normal.cross(x) / area;
    let (a, b) = (Vec2::new(length, 0.0), Vec2::new(e2.dot(x), e2.dot(y)));
    let (d1, d2) = (
        coordinates[1] - coordinates[0],
        coordinates[2] - coordinates[0],
    );
    // The texture coordinates' change per unit along the plane: J = D E⁻¹.
    let world = glam::Mat2::from_cols(a, b);
    let texture = glam::Mat2::from_cols(d1, d2);
    let jacobian = texture * world.inverse();
    let (smallest, largest) = singular_values(jacobian);
    if largest <= 1e-12 || !largest.is_finite() {
        return None;
    }
    Some(smallest.max(largest / MAX_ANISOTROPY))
}

/// A 2×2 matrix's smallest and largest singular values: how little and how
/// much it stretches a unit step.
fn singular_values(m: glam::Mat2) -> (f32, f32) {
    let frobenius = m.x_axis.length_squared() + m.y_axis.length_squared();
    let det = m.determinant().abs();
    let spread = (frobenius * frobenius - 4.0 * det * det).max(0.0).sqrt();
    let largest = ((frobenius + spread) * 0.5).sqrt();
    let smallest = if largest > 0.0 { det / largest } else { 0.0 };
    (smallest, largest)
}

/// How a frame's views read textures: the camera's width of a pixel a
/// stud away, the finest texel of the sun's shadow maps, and each lamp
/// casting shadows: where it is, its reach, its texels' width a stud away
/// and its near distance.
#[derive(Clone, Debug, Default)]
pub(super) struct NeedView {
    pub(super) camera: Vec3,
    pub(super) pixel_per_stud: f32,
    pub(super) sun_texel: Option<f32>,
    pub(super) lamps: Vec<Lamp>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Lamp {
    pub(super) position: Vec3,
    pub(super) range: f32,
    pub(super) texel_per_stud: f32,
    pub(super) near: f32,
}

/// A read standing for a mesh whose footprint isn't known yet: below any
/// real one (0 reads the whole texture), so it wins a texture's least.
const UNKNOWN: f32 = -1.0;

/// The texture slots that hold a cut-out's alpha: base colour and opacity
/// (`material_textures`' order).
const ALPHA_SLOTS: [usize; 2] = [0, 6];

/// Whether `item`'s textures are read only as the standard shader reads
/// them, at the level its pixels' footprints ask for.
fn sized_by_footprint(item: &DrawItem) -> bool {
    let material = &item.material;
    matches!(item.shape, Shape::Mesh(_))
        && item.uv_tile == 0.0
        && item.skin.is_none()
        && material.terrain.is_none()
        && material.water.is_none()
        && material.surface_shader.is_none()
        && matches!(material.shading, Shading::Standard | Shading::Unlit)
}

/// The fewest texture coordinates (per unit of texture) one pixel of
/// `item` spans, for its textures in general and for the one holding its
/// alpha, as `view` reads it: 0 when it may be read at full size.
fn item_reads(item: &DrawItem, footprint: &MeshFootprint, view: &NeedView) -> (f32, f32) {
    if footprint.density <= 0.0 {
        return (0.0, 0.0);
    }
    let scale = scale_of(&item.transform);
    let uv_scale = item.material.uv_scale[0]
        .abs()
        .min(item.material.uv_scale[1].abs());
    if scale <= 0.0 || !scale.is_finite() || uv_scale <= 0.0 {
        return (0.0, 0.0);
    }
    let center = item.transform.transform_point3(footprint.center);
    let radius = footprint.radius * scale + item.sway.map_or(0.0, |sway| sway.reach());
    // Coordinates a stud of the item spans, at the fewest.
    let per_stud = footprint.density * uv_scale / scale;
    let distance = ((view.camera - center).length() - radius).max(0.0);
    let camera = distance * view.pixel_per_stud * per_stud;
    // Only a cut-out's shadow reads its alpha (`fs_shadow_cut_out`).
    if !item.casts_shadow || item.material.alpha_cutoff <= 0.0 {
        return (camera, camera);
    }
    let mut alpha = camera;
    if let Some(texel) = view.sun_texel {
        alpha = alpha.min(texel * per_stud);
    }
    for lamp in &view.lamps {
        let away = (lamp.position - center).length();
        if away - radius < lamp.range {
            let near = (away - radius).max(lamp.near);
            alpha = alpha.min(near * lamp.texel_per_stud * per_stud);
        }
    }
    (camera, alpha)
}

/// The largest stretch of `transform` along any axis.
fn scale_of(transform: &Mat4) -> f32 {
    transform
        .x_axis
        .truncate()
        .length()
        .max(transform.y_axis.truncate().length())
        .max(transform.z_axis.truncate().length())
}

/// How many of a texture's largest levels a view reading `reads`
/// coordinates a pixel can do without, for a texture of `base` size
/// (`GpuTexture::base`) stored as `texels`.
pub(super) fn droppable(reads: f32, base: (u32, u32, u32), texels: Texels) -> u32 {
    if reads <= 0.0 || !reads.is_finite() {
        return 0;
    }
    // Texels a pixel spans in the texture's shorter direction, at least.
    let texels_per_pixel = reads * base.0.min(base.1) as f32;
    let level = texels_per_pixel.log2().floor() as i32 - MARGIN;
    (level.max(0) as u32).min(texels.max_dropped(base))
}

/// A run of items with the same textures (by pointer), and the least
/// coordinates a pixel of them spans, for the alpha slots and the rest.
struct Run<'a> {
    textures: [Option<&'a Arc<dyn TextureSource>>; MATERIAL_TEXTURES],
    camera: f32,
    alpha: f32,
}

impl Default for Run<'_> {
    fn default() -> Self {
        Self {
            textures: [None; MATERIAL_TEXTURES],
            camera: f32::INFINITY,
            alpha: f32::INFINITY,
        }
    }
}

impl<'a> Run<'a> {
    fn of(textures: &[Option<&'a Arc<dyn TextureSource>>; MATERIAL_TEXTURES]) -> Self {
        Self {
            textures: *textures,
            ..Self::default()
        }
    }

    /// Whether `textures` are this run's, the same ones in the same slots.
    fn is_of(&self, textures: &[Option<&Arc<dyn TextureSource>>; MATERIAL_TEXTURES]) -> bool {
        self.textures
            .iter()
            .zip(textures)
            .all(|(mine, theirs)| match (mine, theirs) {
                (Some(mine), Some(theirs)) => Arc::ptr_eq(mine, theirs),
                (None, None) => true,
                _ => false,
            })
    }

    fn add_to(&self, reads: &mut FxHashMap<u64, f32>) {
        for (slot, texture) in self.textures.iter().enumerate() {
            let Some(texture) = texture else { continue };
            let least = if ALPHA_SLOTS.contains(&slot) {
                self.alpha
            } else {
                self.camera
            };
            reads
                .entry(texture.key())
                .and_modify(|read| *read = read.min(least))
                .or_insert(least);
        }
    }
}

/// Each texture's level need, kept between frames.
pub(super) struct TextureNeeds {
    /// Keep every level of every texture (`AXCENITY_ALL_TEXTURE_LEVELS`,
    /// or a test comparing).
    pub(super) keep_all: bool,
    /// Each mesh's footprint, by key, with the version it's of and the
    /// last pass that saw it.
    footprints: FxHashMap<u64, (u64, MeshFootprint, AtomicU64)>,
    /// Passes made.
    passes: u64,
    /// The fewest coordinates a pixel spans, per surface texture the last
    /// pass saw (0: read at full size).
    reads: FxHashMap<u64, f32>,
    /// The same for the pass under way, its slices so far.
    pending: FxHashMap<u64, f32>,
    /// The slice the next frame looks at.
    slice: u64,
    /// Each texture's levels left out for its need, and a coarser need
    /// being held ([`HOLD_FRAMES`]).
    holds: FxHashMap<u64, Hold>,
    /// Where the camera was and how far it was zoomed when the pass under
    /// way began.
    began: Option<(Vec3, f32)>,
}

impl Default for TextureNeeds {
    fn default() -> Self {
        Self {
            keep_all: all_levels_asked(),
            footprints: FxHashMap::default(),
            passes: 0,
            reads: FxHashMap::default(),
            pending: FxHashMap::default(),
            slice: 0,
            holds: FxHashMap::default(),
            began: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Hold {
    applied: u32,
    /// The least of the coarser needs seen since `since`, or 0.
    held: u32,
    since: u64,
}

impl TextureNeeds {
    /// Looks at the next slice of `list` ([`SLICES`]), ending a pass at
    /// the last; or at all of it at once when the camera jumped or zoomed
    /// since the pass began ([`JUMP`], [`JUMP_ZOOM`]), or on the first.
    pub(super) fn update(&mut self, list: &DrawList, view: &NeedView) {
        // Every level is kept whatever a look finds.
        if self.keep_all {
            return;
        }
        let jumped = self.began.is_none_or(|(camera, angle)| {
            let zoom = (angle / view.pixel_per_stud.max(f32::MIN_POSITIVE)).max(1e-6);
            camera.distance(view.camera) > JUMP || !(1.0 / JUMP_ZOOM..=JUMP_ZOOM).contains(&zoom)
        });
        if jumped {
            self.slice = 0;
            self.pending.clear();
        }
        if self.slice == 0 {
            self.began = Some((view.camera, view.pixel_per_stud));
        }
        let pass = self.passes + 1;
        let count = list.items.len() + list.chunks.iter().map(|c| c.items.len()).sum::<usize>();
        let (start, end) = if jumped {
            (0, count)
        } else {
            let at = |slice: u64| (count as u64 * slice / SLICES) as usize;
            (at(self.slice), at(self.slice + 1))
        };
        // Items come in runs of one mesh and material: the last one's
        // footprint and textures are looked up once a run, and each mesh
        // once a part (a scatter's runs take turns with the same few
        // meshes).
        // Shared among the renderer's threads: each part of the items gives
        // its textures' least reads and the meshes it found no footprint
        // for, whose items read their textures whole this time.
        let chunked = list.chunks.iter().flat_map(|chunk| chunk.items.iter());
        let items: Vec<&DrawItem> = list
            .items
            .iter()
            .chain(chunked)
            .skip(start)
            .take(end - start)
            .collect();
        let footprints = &self.footprints;
        let look = |part: &[&DrawItem]| {
            let mut reads: FxHashMap<u64, f32> = FxHashMap::default();
            let mut missing: Vec<Arc<dyn MeshSource>> = Vec::new();
            let mut seen: FxHashMap<u64, Option<MeshFootprint>> = FxHashMap::default();
            let mut last_mesh: Option<(u64, Option<MeshFootprint>)> = None;
            let mut run = Run::default();
            for item in part {
                let textures = material_textures(item);
                let (camera, alpha) = match &item.shape {
                    Shape::Mesh(mesh) if sized_by_footprint(item) => {
                        let key = mesh.key();
                        let found = match last_mesh {
                            Some((last, found)) if last == key => found,
                            _ => {
                                let found = *seen.entry(key).or_insert_with(|| {
                                    let found = footprints
                                        .get(&key)
                                        .filter(|known| known.0 == mesh.version())
                                        .map(|known| {
                                            known.2.store(pass, Ordering::Relaxed);
                                            known.1
                                        });
                                    if found.is_none() {
                                        missing.push(mesh.clone());
                                    }
                                    found
                                });
                                last_mesh = Some((key, found));
                                found
                            }
                        };
                        // Not worked out yet (it is after this look): its
                        // textures count as unseen, so the next look sizes
                        // them at once.
                        found.map_or((UNKNOWN, UNKNOWN), |print| item_reads(item, &print, view))
                    }
                    _ => (0.0, 0.0),
                };
                if !run.is_of(&textures) {
                    run.add_to(&mut reads);
                    run = Run::of(&textures);
                }
                run.camera = run.camera.min(camera);
                run.alpha = run.alpha.min(alpha);
            }
            run.add_to(&mut reads);
            (reads, missing)
        };
        let parts = super::parallel::map_heavy_parts(&items, (4096, 2048), look);
        // Each mesh no part knew is worked out once, however many parts
        // and runs met it: a footprint walks every triangle of the mesh
        // and its levels of detail, so one per item froze the first frame
        // of a big scene for most of a minute (Overgrown Street: 138,000
        // footprints of 232 meshes).
        let mut new_meshes: FxHashMap<u64, Arc<dyn MeshSource>> = FxHashMap::default();
        for (reads, missing) in parts {
            for (key, read) in reads {
                self.pending
                    .entry(key)
                    .and_modify(|least| *least = least.min(read))
                    .or_insert(read);
            }
            for mesh in missing {
                new_meshes.entry(mesh.key()).or_insert(mesh);
            }
        }
        let new_meshes: Vec<Arc<dyn MeshSource>> = new_meshes.into_values().collect();
        let prints = super::parallel::map_each(&new_meshes, new_meshes.len() > 1, |mesh| {
            footprint(mesh.as_ref())
        });
        for (mesh, print) in new_meshes.iter().zip(prints) {
            self.footprints
                .insert(mesh.key(), (mesh.version(), print, AtomicU64::new(pass)));
        }
        if !jumped && self.slice + 1 < SLICES {
            self.slice += 1;
            return;
        }
        // The pass ends.
        self.slice = 0;
        self.passes = pass;
        self.reads = std::mem::take(&mut self.pending);
        // Meshes unseen for a while go (they're worked out again if they
        // come back).
        if pass.is_multiple_of(FORGET_MESHES_AFTER) {
            self.footprints.retain(|_, (_, _, seen)| {
                seen.load(Ordering::Relaxed) + FORGET_MESHES_AFTER > pass
            });
        }
        // Everything else that draws a surface texture reads it whole.
        let others = list
            .sprites
            .iter()
            .filter_map(|sprite| sprite.texture.as_ref())
            .chain(
                list.particle_emitters
                    .iter()
                    .filter_map(|e| e.look.texture.as_ref()),
            )
            .chain(
                list.decals
                    .iter()
                    .filter_map(|decal| decal.texture.as_ref()),
            );
        for texture in others {
            self.reads.insert(texture.key(), 0.0);
        }
    }

    /// How many of texture `key`'s largest levels to leave out for its need
    /// this frame, with `base` and `texels` its GPU copy's
    /// (`GpuTexture::base`, `texels`). A finer need is met at once; a
    /// coarser one once it has lasted [`HOLD_FRAMES`], except for a texture
    /// seen here for the first time (just uploaded). A texture the last
    /// pass didn't see keeps what it has.
    pub(super) fn levels(
        &mut self,
        key: u64,
        (base, texels): ((u32, u32, u32), Texels),
        frame: u64,
    ) -> u32 {
        if self.keep_all {
            return 0;
        }
        // A texture no pass has seen yet (uploaded before one looked, or
        // drawn on a mesh whose footprint wasn't known) keeps what it has,
        // and counts as new until one does.
        let Some(&reads) = self.reads.get(&key).filter(|&&reads| reads != UNKNOWN) else {
            return self.holds.get(&key).map_or(0, |hold| hold.applied);
        };
        let new = !self.holds.contains_key(&key);
        let hold = self.holds.entry(key).or_default();
        let wanted = droppable(reads, base, texels);
        // A finer need, or a texture's first, is met at once.
        if wanted <= hold.applied || new {
            *hold = Hold {
                applied: wanted,
                ..Hold::default()
            };
        } else if hold.held == 0 {
            hold.held = wanted;
            hold.since = frame;
        } else {
            hold.held = hold.held.min(wanted);
            if frame >= hold.since + HOLD_FRAMES {
                *hold = Hold {
                    applied: hold.held,
                    ..Hold::default()
                };
            }
        }
        hold.applied
    }

    /// The levels left out of texture `key` for its need so far.
    pub(super) fn applied(&self, key: u64) -> u32 {
        self.holds.get(&key).map_or(0, |hold| hold.applied)
    }

    /// Forgets the textures `held` says are no longer on the GPU.
    pub(super) fn retain(&mut self, held: impl Fn(u64) -> bool) {
        self.holds.retain(|key, _| held(*key));
    }
}

impl super::ScenePipeline {
    /// How this frame's views read textures (see [`NeedView`]).
    pub(super) fn need_view(&self, list: &DrawList) -> NeedView {
        use super::lighting::{
            cascade_ends, point_shadow, shadows_drawn, slice_sphere, spot_shadow,
        };
        let (width, height) = self.frame_targets.size;
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let tan_half = (list.camera.fov_y_degrees.to_radians() * 0.5).tan();
        let sun_texel = shadows_drawn(list.shadows, &self.graphics).map(|(shadows, map)| {
            // The first cascade is the finest; those skipped under ray
            // traced shadows only make the first drawn one coarser.
            let aspect = width / height;
            let k2 = tan_half * tan_half * (1.0 + aspect * aspect);
            let distance = shadows
                .distance
                .clamp(super::NEAR_PLANE * 4.0, super::FAR_PLANE);
            let first = cascade_ends(distance, map.cascades as usize, self.graphics.headset)[0];
            2.0 * slice_sphere(super::NEAR_PLANE, first, k2).1 / map.size as f32
        });
        let quality = self.graphics.shadow_quality;
        let mut lamps = Vec::new();
        for light in &list.lights {
            let lamp = |(texel_per_stud, near): (f32, f32)| Lamp {
                position: light.position,
                range: light.range,
                texel_per_stud,
                near: if near.is_finite() {
                    near.max(0.05)
                } else {
                    0.05
                },
            };
            if let Some(map) = quality.spot_map()
                && let Some((_, texel)) = spot_shadow(light, map.size)
            {
                let near = light
                    .cone
                    .and_then(|cone| cone.shadows)
                    .map_or(0.0, |s| s.near);
                lamps.push(lamp((texel, near)));
            } else if let Some(map) = quality.point_map()
                && let Some((_, texel)) = point_shadow(light, map.size)
            {
                let near = light
                    .point_shadows
                    .map_or(0.0, |s| s.near.into_iter().fold(f32::INFINITY, f32::min));
                lamps.push(lamp((texel, near)));
            }
        }
        NeedView {
            camera: list.camera.position,
            pixel_per_stud: 2.0 * tan_half / height,
            sun_texel,
            lamps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mesh of `cuts`² squares over the unit square, mapped 1:1.
    struct Sheet(Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<u32>, u64);

    impl Sheet {
        fn new(key: u64, cuts: u32) -> Self {
            let side = cuts + 1;
            let (mut positions, mut uvs, mut indices) = (Vec::new(), Vec::new(), Vec::new());
            for row in 0..side {
                for column in 0..side {
                    let (x, y) = (column as f32 / cuts as f32, row as f32 / cuts as f32);
                    positions.push([x - 0.5, y - 0.5, 0.0]);
                    uvs.push([x, y]);
                }
            }
            for row in 0..cuts {
                for column in 0..cuts {
                    let corner = row * side + column;
                    indices.extend([corner, corner + 1, corner + side + 1]);
                    indices.extend([corner, corner + side + 1, corner + side]);
                }
            }
            Self(positions, uvs, indices, key)
        }
    }

    impl MeshSource for Sheet {
        fn key(&self) -> u64 {
            self.3
        }
        fn positions(&self) -> &[[f32; 3]] {
            &self.0
        }
        fn normals(&self) -> &[[f32; 3]] {
            &self.0
        }
        fn uvs(&self) -> &[[f32; 2]] {
            &self.1
        }
        fn indices(&self) -> &[u32] {
            &self.2
        }
    }

    #[test]
    fn a_sheets_footprint_is_its_ball_and_its_mapping() {
        let print = footprint(&Sheet::new(1, 8));
        assert!(print.center.length() < 1e-6);
        assert!((print.radius - 0.5_f32.sqrt()).abs() < 1e-5);
        assert!((print.density - 1.0).abs() < 1e-4, "{}", print.density);
    }

    #[test]
    fn a_sliver_with_its_coordinates_in_a_line_doesnt_ask_for_the_whole_texture() {
        let mut sheet = Sheet::new(1, 8);
        // Three corners nearly in a line along a row, as simplifying leaves
        // them: its coordinates are in a line, so alone it would read the
        // texture finely (its stretch over 16 samples).
        let first = sheet.0.len() as u32;
        sheet
            .0
            .extend([[-0.5, 0.0, 0.0], [0.0, 1e-6, 0.0], [0.5, 0.0, 0.0]]);
        sheet.1.extend([[0.0, 0.5], [0.5, 0.5], [1.0, 0.5]]);
        sheet.2.extend([first, first + 1, first + 2]);
        let print = footprint(&sheet);
        assert!((print.density - 1.0).abs() < 1e-4, "{}", print.density);
        // A real part of the surface with fewer coordinates a stud still
        // counts: its first row of squares spans a quarter as many.
        let mut coarse = Sheet::new(1, 8);
        for uv in &mut coarse.1[9..18] {
            uv[1] *= 0.25;
        }
        let density = footprint(&coarse).density;
        assert!((density - 0.25).abs() < 1e-4, "{density}");
    }

    /// A [`Sheet`] that counts how often its triangles are read.
    struct Counted(Sheet, std::sync::atomic::AtomicUsize);

    impl MeshSource for Counted {
        fn key(&self) -> u64 {
            self.0.key()
        }
        fn positions(&self) -> &[[f32; 3]] {
            self.0.positions()
        }
        fn normals(&self) -> &[[f32; 3]] {
            self.0.normals()
        }
        fn uvs(&self) -> &[[f32; 2]] {
            self.0.uvs()
        }
        fn indices(&self) -> &[u32] {
            self.1.fetch_add(1, Ordering::Relaxed);
            self.0.indices()
        }
    }

    /// A plain item drawing `mesh` at `index`'s place, with `texture`.
    fn item_of(mesh: &Arc<dyn MeshSource>, texture: u64, index: u32) -> DrawItem {
        struct Flat(u64);
        impl crate::draw_list::TextureSource for Flat {
            fn key(&self) -> u64 {
                self.0
            }
            fn size(&self) -> (u32, u32) {
                (1, 1)
            }
            fn rgba(&self) -> &[u8] {
                &[255; 4]
            }
        }
        DrawItem {
            shape: Shape::Mesh(mesh.clone()),
            transform: Mat4::from_translation(Vec3::new(index as f32, 0.0, 0.0)),
            material: crate::draw_list::Material {
                base_color_texture: Some(Arc::new(Flat(texture))),
                ..Default::default()
            },
            uv_tile: 0.0,
            casts_shadow: true,
            id: u64::from(index),
            cull_distance: 0.0,
            skin: None,
            sway: None,
            decal_role: Default::default(),
            lod_bias: 1.0,
            weather: Default::default(),
        }
    }

    /// The first look at a scene works each mesh's footprint out once,
    /// though its items come in many short runs, taking turns with other
    /// meshes, over many of the threads' parts (as a scatter's do). It
    /// used to work one out each time a run met a mesh, which froze
    /// Overgrown Street's first frame for 40 seconds.
    #[test]
    fn a_first_look_works_each_mesh_out_once() {
        let counted: Vec<Arc<Counted>> = (0..3)
            .map(|key| Arc::new(Counted(Sheet::new(key, 4), Default::default())))
            .collect();
        let meshes: Vec<Arc<dyn MeshSource>> = counted
            .iter()
            .map(|mesh| mesh.clone() as Arc<dyn MeshSource>)
            .collect();
        let mut list = crate::renderer::tests::list_of(Vec::new());
        for index in 0..30_000_u32 {
            let kind = index as usize % meshes.len();
            list.items
                .push(item_of(&meshes[kind], kind as u64 + 100, index));
        }
        let view = NeedView {
            camera: Vec3::new(0.0, 2.0, 0.0),
            pixel_per_stud: 0.001,
            sun_texel: None,
            lamps: Vec::new(),
        };
        let mut needs = TextureNeeds {
            keep_all: false,
            ..TextureNeeds::default()
        };
        // The first look takes in the whole list at once.
        needs.update(&list, &view);
        for mesh in &counted {
            assert_eq!(mesh.1.load(Ordering::Relaxed), 1, "mesh {}", mesh.key());
        }
        // Known from then on: later looks work none out again, and size
        // each texture.
        for _ in 0..SLICES {
            needs.update(&list, &view);
        }
        for mesh in &counted {
            assert_eq!(mesh.1.load(Ordering::Relaxed), 1, "mesh {}", mesh.key());
        }
        for texture in 100..103 {
            let reads = needs.reads.get(&texture).copied();
            assert!(reads.is_some_and(|reads| reads > 0.0), "{reads:?}");
        }
    }

    /// How long a look at a list as big as Desert Homestead's takes (116,000
    /// items of 60 meshes and materials, in runs as a scatter makes them):
    /// `cargo test -p axcenity-render --release -- --ignored a_look_at --nocapture`.
    #[test]
    #[ignore]
    fn a_look_at_a_big_list_is_quick() {
        let meshes: Vec<Arc<dyn MeshSource>> = (0..60)
            .map(|key| Arc::new(Sheet::new(key, 40)) as Arc<dyn MeshSource>)
            .collect();
        struct Flat(u64);
        impl crate::draw_list::TextureSource for Flat {
            fn key(&self) -> u64 {
                self.0
            }
            fn size(&self) -> (u32, u32) {
                (1, 1)
            }
            fn rgba(&self) -> &[u8] {
                &[255; 4]
            }
        }
        let mut list = crate::renderer::tests::list_of(Vec::new());
        for index in 0..116_000_u32 {
            let kind = (index / 2000) as usize % 60;
            let material = crate::draw_list::Material {
                base_color_texture: Some(Arc::new(Flat(kind as u64 + 1000))),
                ..Default::default()
            };
            list.items.push(DrawItem {
                shape: Shape::Mesh(meshes[kind].clone()),
                transform: Mat4::from_translation(Vec3::new(
                    (index % 400) as f32 * 3.0,
                    0.0,
                    (index / 400) as f32 * 3.0,
                )),
                material,
                uv_tile: 0.0,
                casts_shadow: true,
                id: u64::from(index),
                cull_distance: 0.0,
                skin: None,
                sway: None,
                decal_role: Default::default(),
                lod_bias: 1.0,
                weather: Default::default(),
            });
        }
        let view = NeedView {
            camera: Vec3::new(10.0, 2.0, 10.0),
            pixel_per_stud: 0.001,
            sun_texel: Some(0.004),
            lamps: Vec::new(),
        };
        let mut needs = TextureNeeds::default();
        needs.update(&list, &view);
        let start = std::time::Instant::now();
        for _ in 0..20 * SLICES {
            needs.update(&list, &view);
        }
        let frame = start.elapsed() / (20 * SLICES) as u32;
        println!(
            "a look at 116,000 items: {:?} a frame, {:?} a pass",
            frame,
            frame * SLICES as u32
        );
    }

    #[test]
    fn a_triangle_mapped_evenly_spans_its_coordinates_per_unit() {
        // A unit right triangle mapped 1:1 spans 1 coordinate a unit;
        // twice the size in the texture, 2.
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let even = [Vec2::ZERO, Vec2::X, Vec2::Y];
        let density = triangle_density(corners, even).unwrap();
        assert!((density - 1.0).abs() < 1e-5, "{density}");
        let doubled = triangle_density(corners, even.map(|uv| uv * 2.0)).unwrap();
        assert!((doubled - 2.0).abs() < 1e-5, "{doubled}");
        // Turned in space, the same.
        let turned = corners.map(|c| glam::Quat::from_rotation_y(0.7) * c * 3.0);
        let far = triangle_density(turned, even).unwrap();
        assert!((far - 1.0 / 3.0).abs() < 1e-5, "{far}");
    }

    #[test]
    fn a_stretched_mapping_is_read_by_its_short_side_or_its_long_side_over_16() {
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
        // 4 coordinates a unit across, 1 down: read as 1.
        let stretched = [Vec2::ZERO, Vec2::new(4.0, 0.0), Vec2::Y];
        assert!((triangle_density(corners, stretched).unwrap() - 1.0).abs() < 1e-5);
        // 64 across, 1 down: anisotropic filtering reads it as 64 / 16.
        let thin = [Vec2::ZERO, Vec2::new(64.0, 0.0), Vec2::Y];
        assert!((triangle_density(corners, thin).unwrap() - 4.0).abs() < 1e-4);
        // A line in the texture: by its stretch over 16 (32 along x and 16
        // along y both land on it: √(32² + 16²)).
        let line = [Vec2::ZERO, Vec2::new(32.0, 0.0), Vec2::new(16.0, 0.0)];
        let expected = (32.0_f32 * 32.0 + 16.0 * 16.0).sqrt() / 16.0;
        assert!((triangle_density(corners, line).unwrap() - expected).abs() < 1e-3);
        // One point, or a triangle with no area: not counted.
        assert_eq!(triangle_density(corners, [Vec2::ONE; 3]), None);
        assert_eq!(
            triangle_density([Vec3::ZERO, Vec3::X, Vec3::X * 2.0], stretched),
            None
        );
    }

    #[test]
    fn levels_go_only_where_a_pixel_spans_two_texels_more_than_the_margin() {
        let base = (1024, 1024, 11);
        // A pixel spanning 1/1024 of the texture reads level 0: all kept.
        assert_eq!(droppable(1.0 / 1024.0, base, Texels::Bc7), 0);
        // Spanning 4 texels it reads level 2; one more is kept.
        assert_eq!(droppable(4.0 / 1024.0, base, Texels::Bc7), 1);
        assert_eq!(droppable(64.0 / 1024.0, base, Texels::Bc7), 5);
        // Never past what a block format can start at (4×4).
        assert_eq!(
            droppable(1.0, base, Texels::Bc7),
            Texels::Bc7.max_dropped(base)
        );
        // Read anywhere at full size: nothing goes.
        assert_eq!(droppable(0.0, base, Texels::Rgba8), 0);
        // A wide texture goes by its shorter side.
        assert_eq!(droppable(4.0 / 256.0, (1024, 256, 11), Texels::Rgba8), 1);
    }

    #[test]
    fn a_finer_need_is_met_at_once_and_a_coarser_one_once_it_lasts() {
        let mut needs = TextureNeeds::default();
        let base = ((1024, 1024, 11), Texels::Rgba8);
        needs.reads.insert(7, 64.0 / 1024.0);
        // Just uploaded: straight to its need.
        assert_eq!(needs.levels(7, base, 1), 5);
        // Nearer: back at once.
        needs.reads.insert(7, 4.0 / 1024.0);
        assert_eq!(needs.levels(7, base, 2), 1);
        // Farther again: held a while, then the least need seen meanwhile.
        needs.reads.insert(7, 64.0 / 1024.0);
        assert_eq!(needs.levels(7, base, 3), 1);
        needs.reads.insert(7, 16.0 / 1024.0);
        assert_eq!(needs.levels(7, base, 3 + HOLD_FRAMES - 1), 1);
        needs.reads.insert(7, 64.0 / 1024.0);
        assert_eq!(needs.levels(7, base, 3 + HOLD_FRAMES), 3);
        // Not seen by the last pass: kept as it is.
        needs.reads.clear();
        assert_eq!(needs.levels(7, base, 500), 3);
        // Uploaded before a pass saw it: whole, then straight to its need.
        assert_eq!(needs.levels(9, base, 500), 0);
        needs.reads.insert(9, 64.0 / 1024.0);
        assert_eq!(needs.levels(9, base, 501), 5);
    }
}
