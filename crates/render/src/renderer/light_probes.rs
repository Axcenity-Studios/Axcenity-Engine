//! Light probe volumes (graphics Phase 19).
//!
//! Each volume's grid of baked probes is uploaded once into one storage
//! buffer, four `vec4`s a probe (its spherical harmonics coefficients, rgb
//! each; the first's `w` is 1 for a probe baked inside a solid, which
//! surfaces leave out, roadmap R18.2). Surfaces inside a volume's box blend the eight probes around them
//! for their diffuse environment light, in place of the sky's
//! (`surrounding_diffuse` in lighting.wgsl). The buffer is rewritten only
//! when the volumes drawn change, and shrinks back to one blank probe while
//! there are none. With real-time GI on (Phase 20), `realtime_gi.rs`
//! writes freshly traced probes over the baked ones in place, marking each
//! (the second coefficient's `w` is 1) so its sky light isn't added again.
//!
//! A bake that keeps its sky light apart (roadmap R18.3) has a second set
//! of four coefficients a probe after all the volumes' probes. Surfaces add
//! that set times the sky drawn now over the sky it was baked with, minus
//! one, per channel, so a sky that dims or changes color relights the
//! volume. While the sky is as baked, nothing is added.
//!
//! With ray traced GI on (`ray_gi.rs`), the camera brings probes of its own
//! too, with no bake (each starts unusable until traced): a fine grid
//! around it, first in the buffer and first to be read, and coarser grids
//! (cascades) around that, last, out to the rays' reach, so GI fades out
//! far away instead of stopping a few spacings from the camera. As the
//! camera moves a spacing, each grid moves with it and its probes are
//! copied along on the GPU, so only the row it moves into starts again.

use bytemuck::{Pod, Zeroable};
use glam::{IVec3, Quat, Vec3};
use wgpu::util::DeviceExt;

use crate::draw_list::{LightProbeGrid, LightProbeVolume};

use super::probes::{box_distance, to_box_rows};

/// The most volumes drawn at once: the nearest to the camera. Must match
/// `MAX_VOLUMES` in lighting.wgsl.
pub(super) const MAX_VOLUMES: usize = 8;

/// The most probes one volume may have, so a hand-made draw list can't ask
/// for a buffer larger than the GPU allows.
const MAX_PROBES_PER_VOLUME: usize = 64 * 64 * 64;

/// One probe as the shaders read it: four coefficients, rgb each. The w
/// of the first is 1 for a probe that's not to be used (ray_gi.wgsl).
type ProbeTexels = [[f32; 4]; 4];

/// Each of the camera's grids of probes (with ray traced GI): so many
/// along X, Y and Z.
pub(super) const CAMERA_PROBES: [u32; 3] = [16, 8, 16];
/// How far apart the probes of each of the camera's grids stand, in
/// units, finest first: the finest fine enough for a room to get its own
/// light, each coarser one four times wider (24, 96, 384 and 1,536 units
/// to either side), so GI reaches as far as the rays do (`cascades_for`).
pub(super) const CAMERA_SPACINGS: [f32; 4] = [3.0, 12.0, 48.0, 192.0];
/// How far inside each of the camera's boxes, in its spacings, its light
/// fades in (over the next coarser grid's, or the sky's past the last).
const CAMERA_BLEND_SPACINGS: f32 = 2.0;
/// Stands for the camera's grids among the bakes' keys (minus each grid's
/// place).
const CAMERA_KEY: u64 = u64::MAX;
/// Places kept for what the camera's grids' rays find (`cache_slot`):
/// every probe of all four.
const CAMERA_SLOTS: u32 =
    CAMERA_SPACINGS.len() as u32 * CAMERA_PROBES[0] * CAMERA_PROBES[1] * CAMERA_PROBES[2];
/// Places for what probes' rays find, the camera's and then a bake's
/// (`cache_slot`); a bake's probes past these are traced each time.
pub(super) const CACHED_PROBES: u32 = CAMERA_SLOTS + 2048;
/// A probe's visibility in the buffer (ray traced GI's, lighting.wgsl's
/// `probe_visibility`): an octahedral map 8 texels a side of two numbers
/// each, two texels a `vec4` (32), then how far its rays moved it off its
/// grid point (xyz, `ray_gi.wgsl`'s `gi_relocate`). Must match
/// `PROBE_SEEN_ENTRIES` in lighting.wgsl (in `vec4`s).
pub(super) const SEEN_ENTRIES: u32 = 33;
/// A probe's visibility in bytes.
const SEEN_BYTES: u64 = 16 * SEEN_ENTRIES as u64;
/// A probe with nothing in it yet: unusable until it's traced.
const UNTRACED: ProbeTexels = [[0.0, 0.0, 0.0, 2.0], [0.0; 4], [0.0; 4], [0.0; 4]];

/// One volume as the shaders read it. Must match `Volume` in lighting.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub(super) struct VolumeRaw {
    /// Turns world space to the box's own: the rows of the matrix (see
    /// `probes::to_box_rows`).
    to_box: [[f32; 4]; 3],
    /// xyz: half the box's size, w: its blend distance.
    extent: [f32; 4],
    /// How many probes stand along the box's own X, Y and Z, then where its
    /// first probe is in the buffer.
    grid: [u32; 4],
    /// xyz: how much of its sky light to add, per channel (the sky drawn
    /// now over the one it was baked with, minus one), w: 1 to add it.
    sky: [f32; 4],
    /// x: where its first probe's sky light is in the buffer.
    sky_first: [u32; 4],
}

/// Where a drawn volume's probes stand, to trace them again.
struct ProbeGrid {
    center: Vec3,
    rotation: Quat,
    half_size: Vec3,
    counts: [u32; 3],
}

/// One of the camera's grids of probes: where it stands and how far it
/// has moved.
struct Cascade {
    /// How far apart its probes stand, in units.
    spacing: f32,
    /// The middle of its box, in spacings.
    cell: IVec3,
    /// How many spacings the box has moved since its probes were last
    /// copied along (by `follow_camera`).
    moved: IVec3,
    /// Where its first probe is in the buffer.
    first: u32,
}

impl Cascade {
    fn new(spacing: f32, camera: Vec3) -> Self {
        Self {
            spacing,
            cell: camera_cell(camera, spacing),
            moved: IVec3::ZERO,
            first: 0,
        }
    }

    /// Its box: its middle and half its size.
    fn volume(&self) -> (Vec3, Vec3) {
        let counts = Vec3::from_array(CAMERA_PROBES.map(|count| count as f32));
        (
            self.cell.as_vec3() * self.spacing,
            counts * self.spacing * 0.5,
        )
    }

    /// The volume the shaders read for it.
    fn raw(&self) -> (ProbeGrid, VolumeRaw) {
        let (center, half_size) = self.volume();
        let [x, y, z] = CAMERA_PROBES;
        let grid = ProbeGrid {
            center,
            rotation: Quat::IDENTITY,
            half_size,
            counts: CAMERA_PROBES,
        };
        let raw = VolumeRaw {
            to_box: to_box_rows(center, Quat::IDENTITY),
            extent: half_size
                .extend(CAMERA_BLEND_SPACINGS * self.spacing)
                .to_array(),
            grid: [x, y, z, self.first],
            sky: [0.0; 4],
            sky_first: [0; 4],
        };
        (grid, raw)
    }
}

/// The camera's probes, and what moving them needs.
struct CameraProbes {
    /// Finest first.
    cascades: Vec<Cascade>,
    /// One grid's worth of untraced probes, copied over the places nothing
    /// moves into.
    untraced: wgpu::Buffer,
    /// One grid's probes as they were before a move, copied from.
    before: wgpu::Buffer,
    /// One grid's probes' visibility as it was before a move.
    before_seen: wgpu::Buffer,
}

impl CameraProbes {
    fn new(device: &wgpu::Device) -> Self {
        let count = camera_probe_count() as usize;
        let untraced = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera light probes (untraced)"),
            contents: bytemuck::cast_slice(&vec![UNTRACED; count]),
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        let before = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera light probes (before a move)"),
            size: buffer_size(count),
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let before_seen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("camera light probes' visibility (before a move)"),
            size: count as u64 * SEEN_BYTES,
            usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            cascades: Vec::new(),
            untraced,
            before,
            before_seen,
        }
    }
}

/// How many probes each of the camera's grids has.
fn camera_probe_count() -> u32 {
    CAMERA_PROBES.iter().product()
}

/// How many of the camera's grids ray traced GI reaching `reach` units
/// uses: the finest, then each coarser one while the one before it stops
/// short of the reach (most of [`CAMERA_SPACINGS`]).
fn cascades_for(reach: f32) -> usize {
    let half_width = |spacing: f32| CAMERA_PROBES[0] as f32 * spacing * 0.5;
    let coarser = CAMERA_SPACINGS[..CAMERA_SPACINGS.len() - 1]
        .iter()
        .take_while(|&&spacing| half_width(spacing) < reach)
        .count();
    1 + coarser
}

/// The spacing nearest `camera`, for a grid `spacing` units apart: the
/// middle of that grid's box.
fn camera_cell(camera: Vec3, spacing: f32) -> IVec3 {
    let cell = (camera / spacing).round();
    if cell.is_finite() {
        cell.as_ivec3()
    } else {
        IVec3::ZERO
    }
}

/// The copies, as (from, to, probes), that move one of the camera's grids
/// along when its box moves `moved` spacings: each row of probes along X
/// that stays inside the box goes from where it stood in `before` to where
/// it stands now. The rest are left untraced.
fn moved_rows(moved: IVec3) -> Vec<(u32, u32, u32)> {
    let [nx, ny, nz] = CAMERA_PROBES.map(|count| count as i32);
    let mut rows = Vec::new();
    let x0 = (-moved.x).max(0);
    let x1 = (nx - moved.x).min(nx);
    if x1 <= x0 {
        return rows;
    }
    for z in 0..nz {
        for y in 0..ny {
            let (from_y, from_z) = (y + moved.y, z + moved.z);
            if !(0..ny).contains(&from_y) || !(0..nz).contains(&from_z) {
                continue;
            }
            let from = x0 + moved.x + nx * (from_y + ny * from_z);
            let to = x0 + nx * (y + ny * z);
            rows.push((from as u32, to as u32, (x1 - x0) as u32));
        }
    }
    rows
}

/// The probes' buffer and which volumes it holds.
pub(super) struct LightProbes {
    buffer: wgpu::Buffer,
    /// The bakes (their keys) in the buffer, in the order they're there:
    /// `CAMERA_KEY` minus the cascade for each of the camera's grids.
    held: Vec<u64>,
    /// The camera's probes, while ray traced GI asks for them.
    camera: Option<CameraProbes>,
    /// The volumes drawn this frame, in the order they're read and in the
    /// buffer: the camera's finest grid, the bakes smallest box first, then
    /// the camera's coarser grids.
    drawn: Vec<VolumeRaw>,
    /// Where their probes stand, in the same order.
    grids: Vec<ProbeGrid>,
    /// The sky each was baked with, if it keeps its sky light apart, in
    /// the same order.
    baked_skies: Vec<Option<Vec3>>,
    /// Where each probe's visibility starts in the buffer, in probes (its
    /// first probe's; then `SEEN_ENTRIES` vec4s a probe, in the probes'
    /// order), or 0 when there's none: only while ray traced GI brings the camera's probes,
    /// whose rays find it (`ray_gi.wgsl`'s `gi_visibility`).
    visibility: u32,
    /// Keeps no visibility (as with `AXCENITY_NO_PROBE_VISIBILITY`), for
    /// tests that compare.
    #[cfg(test)]
    pub(super) visibility_off: bool,
    /// Moves no probe out of what it's inside (as with
    /// `AXCENITY_NO_PROBE_RELOCATION`), for tests that compare.
    #[cfg(test)]
    pub(super) relocation_off: bool,
    /// How many times the buffer has been written, for tests.
    pub(super) uploads: u32,
    /// How many times the camera's probes have been copied along, for
    /// tests.
    pub(super) moves: u32,
}

impl LightProbes {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        Self {
            buffer: probe_buffer(device, 1),
            held: Vec::new(),
            camera: None,
            drawn: Vec::new(),
            grids: Vec::new(),
            baked_skies: Vec::new(),
            visibility: 0,
            #[cfg(test)]
            visibility_off: false,
            #[cfg(test)]
            relocation_off: false,
            uploads: 0,
            moves: 0,
        }
    }

    /// Picks the volumes to draw (the nearest to `camera` with a usable
    /// bake, as many as `MAX_VOLUMES` leaves) and, with `camera_reach`
    /// (ray traced GI's reach), the camera's own grids of probes, and makes
    /// sure the buffer holds their probes, writing it only when they've
    /// changed. True when the buffer was made again, so the frame's
    /// bindings must be too.
    pub(super) fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        volumes: &[LightProbeVolume],
        camera: Vec3,
        camera_reach: Option<f32>,
    ) -> bool {
        let cascades = camera_reach.map_or(0, cascades_for);
        let mut chosen: Vec<&LightProbeVolume> =
            volumes.iter().filter(|volume| usable(volume)).collect();
        let distance =
            |v: &LightProbeVolume| box_distance(v.center, v.rotation, v.half_size, camera);
        chosen.sort_by(|a, b| distance(a).total_cmp(&distance(b)));
        chosen.truncate(MAX_VOLUMES - cascades);
        // The smallest first, so a small box inside a big one wins there.
        let size = |v: &LightProbeVolume| v.half_size.x * v.half_size.y * v.half_size.z;
        chosen.sort_by(|a, b| size(a).total_cmp(&size(b)));

        let camera_keys = (0..cascades as u64).map(|cascade| CAMERA_KEY - cascade);
        let keys: Vec<u64> = camera_keys
            .clone()
            .take(1)
            .chain(chosen.iter().map(|volume| volume.probes.key))
            .chain(camera_keys.skip(1))
            .collect();
        if cascades == 0 {
            self.camera = None;
        } else if let Some(probes) = &mut self.camera
            && keys == self.held
        {
            for cascade in &mut probes.cascades {
                let cell = camera_cell(camera, cascade.spacing);
                cascade.moved += cell - cascade.cell;
                cascade.cell = cell;
            }
        }
        let per_grid = camera_probe_count();
        let baked: u32 = chosen
            .iter()
            .map(|volume| volume.probes.counts.iter().product::<u32>())
            .sum();
        let mut rebind = false;
        if keys != self.held {
            if cascades > 0 {
                let probes = self.camera.get_or_insert_with(|| CameraProbes::new(device));
                probes.cascades = CAMERA_SPACINGS[..cascades]
                    .iter()
                    .map(|&spacing| Cascade::new(spacing, camera))
                    .collect();
            }
            let untraced = |grids: usize| (0..grids * per_grid as usize).map(|_| UNTRACED);
            let mut texels: Vec<ProbeTexels> = untraced(cascades.min(1))
                .chain(
                    chosen
                        .iter()
                        .flat_map(|volume| probe_texels(&volume.probes)),
                )
                .chain(untraced(cascades.saturating_sub(1)))
                .collect();
            // Then the sky light of those that keep it apart.
            texels.extend(
                chosen
                    .iter()
                    .filter_map(|volume| volume.probes.sky.as_ref())
                    .flat_map(|sky| sky.probes.iter())
                    .map(|probe| probe.map(|[r, g, b]| [r, g, b, 0.0])),
            );
            // Then, while rays light them, how far each probe sees each way
            // and where its rays moved it: none until its rays find it (the
            // w of its third coefficient says when they have).
            self.visibility = 0;
            if cascades > 0 && self.keeps_visibility() {
                self.visibility = texels.len() as u32;
                let probes = cascades as u32 * per_grid + baked;
                let entries = probes * SEEN_ENTRIES;
                texels.extend((0..entries.div_ceil(4)).map(|_| [[0.0; 4]; 4]));
            }
            let count = texels.len().max(1);
            if self.buffer.size() != buffer_size(count) {
                self.buffer = probe_buffer(device, count);
                rebind = true;
            }
            if !texels.is_empty() {
                queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(&texels));
                self.uploads += 1;
            }
            self.held = keys;
        }
        // The boxes may have moved although their bakes haven't.
        self.drawn.clear();
        self.grids.clear();
        self.baked_skies.clear();
        let cascades: &mut [Cascade] = match &mut self.camera {
            Some(probes) => &mut probes.cascades,
            None => &mut [],
        };
        // Where each grid of the camera's starts: the finest first, the
        // coarser ones after the bakes.
        let mut first = 0;
        for cascade in cascades.iter_mut() {
            cascade.first = first;
            first += per_grid;
            if cascade.first == 0 {
                first += baked;
            }
        }
        if let Some(finest) = cascades.first() {
            let (grid, raw) = finest.raw();
            self.grids.push(grid);
            self.drawn.push(raw);
            self.baked_skies.push(None);
        }
        let mut first = cascades.len().min(1) as u32 * per_grid;
        let mut sky_first = cascades.len() as u32 * per_grid + baked;
        for volume in chosen {
            let [x, y, z] = volume.probes.counts;
            self.grids.push(ProbeGrid {
                center: volume.center,
                rotation: volume.rotation,
                half_size: volume.half_size,
                counts: volume.probes.counts,
            });
            self.drawn.push(VolumeRaw {
                to_box: to_box_rows(volume.center, volume.rotation),
                extent: volume.half_size.extend(volume.blend_distance).to_array(),
                grid: [x, y, z, first],
                sky: [0.0; 4],
                sky_first: [sky_first, 0, 0, 0],
            });
            first += x * y * z;
            let baked_sky = volume.probes.sky.as_ref().map(|sky| Vec3::from(sky.band0));
            if baked_sky.is_some() {
                sky_first += x * y * z;
            }
            self.baked_skies.push(baked_sky);
        }
        for cascade in cascades.iter().skip(1) {
            let (grid, raw) = cascade.raw();
            self.grids.push(grid);
            self.drawn.push(raw);
            self.baked_skies.push(None);
        }
        rebind
    }

    /// Records copying the camera's probes along into `encoder` for each of
    /// its grids whose box has moved since: each to its new place, and the
    /// places nothing moved into back to untraced. Before anything reads
    /// them this frame.
    pub(super) fn follow_camera(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(probes) = &mut self.camera else {
            return;
        };
        let size = buffer_size(camera_probe_count() as usize);
        let texels = size_of::<ProbeTexels>() as u64;
        let mut moved = false;
        for cascade in &mut probes.cascades {
            if cascade.moved == IVec3::ZERO {
                continue;
            }
            let rows = moved_rows(cascade.moved);
            cascade.moved = IVec3::ZERO;
            let at = u64::from(cascade.first) * texels;
            // One grid at a time through `before`: copies in one encoder
            // happen in order.
            if !rows.is_empty() {
                encoder.copy_buffer_to_buffer(&self.buffer, at, &probes.before, 0, size);
            }
            encoder.copy_buffer_to_buffer(&probes.untraced, 0, &self.buffer, at, size);
            for &(from, to, count) in &rows {
                encoder.copy_buffer_to_buffer(
                    &probes.before,
                    u64::from(from) * texels,
                    &self.buffer,
                    at + u64::from(to) * texels,
                    u64::from(count) * texels,
                );
            }
            // Their visibility goes along the same way. The places nothing
            // moved into keep what they had, but an untraced probe's flag
            // (`UNTRACED`'s third w, 0) says it has none.
            if self.visibility != 0 && !rows.is_empty() {
                let seen = SEEN_BYTES;
                let at = u64::from(self.visibility) * texels + u64::from(cascade.first) * seen;
                let size = probes.before_seen.size();
                encoder.copy_buffer_to_buffer(&self.buffer, at, &probes.before_seen, 0, size);
                for (from, to, count) in rows {
                    encoder.copy_buffer_to_buffer(
                        &probes.before_seen,
                        u64::from(from) * seen,
                        &self.buffer,
                        at + u64::from(to) * seen,
                        u64::from(count) * seen,
                    );
                }
            }
            moved = true;
        }
        self.moves += u32::from(moved);
    }

    /// The frame uniform's volumes, and how many there are, with `sky` the
    /// sky's average light drawn now (`Environment::sky_band0`).
    pub(super) fn uniform(&self, sky: Vec3) -> ([VolumeRaw; MAX_VOLUMES], u32) {
        let mut volumes = [VolumeRaw::default(); MAX_VOLUMES];
        volumes[..self.drawn.len()].copy_from_slice(&self.drawn);
        for (volume, baked) in volumes.iter_mut().zip(&self.baked_skies) {
            if let Some(added) = baked.and_then(|baked| sky_added(baked, sky)) {
                volume.sky = added.extend(1.0).to_array();
            }
        }
        (volumes, self.drawn.len() as u32)
    }

    pub(super) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// How many probes the volumes drawn this frame have.
    pub(super) fn count(&self) -> u32 {
        self.grids
            .iter()
            .map(|grid| grid.counts.iter().product::<u32>())
            .sum()
    }

    /// How many of the buffer's first probes are near the camera: all but
    /// the camera's coarser grids, which ray traced GI traces less often.
    pub(super) fn near_count(&self) -> u32 {
        let coarser = self
            .camera
            .as_ref()
            .map_or(0, |probes| probes.cascades.len().saturating_sub(1));
        self.count() - coarser as u32 * camera_probe_count()
    }

    /// Where probe `index` of the buffer stands in the world, if there's
    /// one: the middle of its cell of its volume's box.
    pub(super) fn point(&self, index: u32) -> Option<Vec3> {
        let (grid, index) = self.grid_of(index)?;
        let [x, y, z] = grid.counts;
        let at = Vec3::new(
            (index % x) as f32,
            (index / x % y) as f32,
            (index / (x * y)) as f32,
        );
        let cell = (at + 0.5) / Vec3::new(x as f32, y as f32, z as f32) - 0.5;
        Some(grid.center + grid.rotation * (cell * 2.0 * grid.half_size))
    }

    /// How far apart probe `index`'s grid's probes stand, along the axis
    /// they're closest on (lighting.wgsl's `probe_spacing` works it out
    /// the same way), if there's such a probe.
    pub(super) fn spacing(&self, index: u32) -> Option<f32> {
        let (grid, _) = self.grid_of(index)?;
        Some(grid_spacing(grid.half_size, grid.counts))
    }

    /// Probe `index`'s grid and its index there.
    fn grid_of(&self, mut index: u32) -> Option<(&ProbeGrid, u32)> {
        for grid in &self.grids {
            let count: u32 = grid.counts.iter().product();
            if index < count {
                return Some((grid, index));
            }
            index -= count;
        }
        None
    }

    /// Whether ray traced GI's probes keep how far they see: unless
    /// `AXCENITY_NO_PROBE_VISIBILITY` is set, to compare without (light
    /// then leaks through walls as before).
    fn keeps_visibility(&self) -> bool {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        #[cfg(test)]
        if self.visibility_off {
            return false;
        }
        !*OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_PROBE_VISIBILITY").is_some())
    }

    /// Whether ray traced GI's rays move a probe that's inside something
    /// out of it (`ray_gi.wgsl`'s `gi_relocate`; only while they keep its
    /// visibility, which keeps where it was moved): unless
    /// `AXCENITY_NO_PROBE_RELOCATION` is set, to compare without (a probe
    /// inside a wall is then left out, as before).
    pub(super) fn relocates(&self) -> bool {
        static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        #[cfg(test)]
        if self.relocation_off {
            return false;
        }
        self.visibility != 0
            && !*OFF.get_or_init(|| std::env::var_os("AXCENITY_NO_PROBE_RELOCATION").is_some())
    }

    /// Where the probes' visibility starts in the buffer, in its `vec4`s
    /// (the frame's `light_probes.z`), or 0 while there's none.
    pub(super) fn visibility_first(&self) -> u32 {
        4 * self.visibility
    }

    /// Calls `each` with the index, place in the world and cache slot
    /// (`cache_slot`) of every probe that has a slot, in the buffer's order.
    pub(super) fn cached_probes(&self, mut each: impl FnMut(u32, Vec3, u32)) {
        let mut first = 0;
        for grid in &self.grids {
            let count: u32 = grid.counts.iter().product();
            for index in first..first + count {
                let Some(slot) = self.cache_slot(index) else {
                    // A bake past the cache's room: so are the rest of it.
                    break;
                };
                if let Some(point) = self.point(index) {
                    each(index, point, slot);
                }
            }
            first += count;
        }
    }

    /// Where probe `index` of the buffer keeps what its rays found, for ray
    /// traced GI to relight it from (`ray_gi.rs`), if it has a place: one of
    /// [`CACHED_PROBES`]. A camera grid's probe has the place of the world
    /// cell it stands in, wrapped round the grid's size, so a probe keeps
    /// its place as the grid moves past it, and the one moving in takes the
    /// place of the one left behind. A bake's probes follow, by their order,
    /// as many as there's room for.
    pub(super) fn cache_slot(&self, mut index: u32) -> Option<u32> {
        let cascades: &[Cascade] = self.camera.as_ref().map_or(&[], |probes| &probes.cascades);
        let per_grid = camera_probe_count();
        let coarser_from = self.grids.len().saturating_sub(cascades.len());
        let mut baked_before = 0;
        for (place, grid) in self.grids.iter().enumerate() {
            let [x, y, z] = grid.counts;
            let count = x * y * z;
            if index >= count {
                index -= count;
                if place > 0 || cascades.is_empty() {
                    baked_before += count;
                }
                continue;
            }
            let cascade = match (place, cascades.is_empty()) {
                (_, true) => None,
                (0, false) => Some(0),
                (place, false) if place > coarser_from => Some(place - coarser_from),
                _ => None,
            };
            let Some(cascade) = cascade else {
                let slot = CAMERA_SLOTS + baked_before + index;
                return (slot < CACHED_PROBES).then_some(slot);
            };
            let counts = IVec3::from_array(CAMERA_PROBES.map(|count| count as i32));
            let at = IVec3::new(
                (index % x) as i32,
                (index / x % y) as i32,
                (index / (x * y)) as i32,
            );
            let world = cascades[cascade].cell + at - counts / 2;
            let wrapped = world.rem_euclid(counts);
            let flat = wrapped.x + counts.x * (wrapped.y + counts.y * wrapped.z);
            return Some(cascade as u32 * per_grid + flat as u32);
        }
        None
    }

    /// Where the first drawn bake's probes start in the buffer, for tests.
    #[cfg(test)]
    pub(super) fn first_bake(&self) -> Option<u32> {
        let after_camera = usize::from(self.camera.is_some());
        let drawn = self.drawn.get(after_camera)?;
        let camera_grid = self.camera.as_ref().is_some_and(|probes| {
            probes
                .cascades
                .iter()
                .any(|cascade| cascade.first == drawn.grid[3])
        });
        (!camera_grid).then_some(drawn.grid[3])
    }

    /// Writes the bakes into the buffer again on the next `prepare`, over
    /// any probes traced since.
    pub(super) fn restore_bakes(&mut self) {
        self.held.clear();
    }
}

/// How much of a volume's sky light to add, per channel, with the sky
/// `baked` with and `now` drawn: now over baked, minus one, or `None` while
/// that's nothing. A channel the baked sky had none of can't be scaled, so
/// it stays as baked.
fn sky_added(baked: Vec3, now: Vec3) -> Option<Vec3> {
    let channel = |baked: f32, now: f32| {
        if baked > 1e-6 && now.is_finite() {
            (now / baked - 1.0).max(-1.0)
        } else {
            0.0
        }
    };
    let added = Vec3::new(
        channel(baked.x, now.x),
        channel(baked.y, now.y),
        channel(baked.z, now.z),
    );
    (added.abs().max_element() > 1e-3).then_some(added)
}

/// How far apart a grid of `counts` probes in a box `half_size` each way
/// has them, along the axis they're closest on.
fn grid_spacing(half_size: Vec3, counts: [u32; 3]) -> f32 {
    let counts = Vec3::from_array(counts.map(|count| count.max(1) as f32));
    (2.0 * half_size / counts).min_element()
}

fn buffer_size(probes: usize) -> u64 {
    (probes * size_of::<ProbeTexels>()) as u64
}

/// A zeroed buffer for `probes` probes.
fn probe_buffer(device: &wgpu::Device, probes: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("light probes"),
        size: buffer_size(probes),
        // Copied from only to check it in tests.
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    })
}

/// Whether `volume` can be drawn: it has as many probes as its grid says
/// (and not too many), and its box is a real box.
/// A volume's probes as the shaders read them, the invalid ones flagged.
fn probe_texels(grid: &LightProbeGrid) -> Vec<ProbeTexels> {
    let mut texels: Vec<ProbeTexels> = grid
        .probes
        .iter()
        .map(|probe| probe.map(|[r, g, b]| [r, g, b, 0.0]))
        .collect();
    for &index in grid.invalid.iter() {
        if let Some(probe) = texels.get_mut(index as usize) {
            probe[0][3] = 1.0;
        }
    }
    texels
}

fn usable(volume: &LightProbeVolume) -> bool {
    let [x, y, z] = volume.probes.counts.map(|count| count as usize);
    let total = x * y * z;
    total > 0
        && total <= MAX_PROBES_PER_VOLUME
        && volume.probes.probes.len() == total
        && volume
            .probes
            .sky
            .as_ref()
            .is_none_or(|sky| sky.probes.len() == total && sky.band0.iter().all(|c| c.is_finite()))
        && volume.half_size.cmpgt(Vec3::ZERO).all()
        && volume.half_size.is_finite()
        && volume.center.is_finite()
        && volume.rotation.is_finite()
        && volume.blend_distance.is_finite()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::Quat;

    use super::*;

    fn volume(counts: [u32; 3], probes: usize) -> LightProbeVolume {
        LightProbeVolume {
            center: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            half_size: Vec3::ONE,
            blend_distance: 1.0,
            probes: LightProbeGrid {
                key: 1,
                counts,
                probes: Arc::new(vec![[[0.0; 3]; 4]; probes]),
                invalid: Arc::default(),
                sky: None,
            },
        }
    }

    #[test]
    fn each_probe_stands_in_the_middle_of_its_cell_of_its_volumes_turned_box() {
        let Some((device, queue)) = crate::renderer::tests::test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut small = volume([2, 1, 3], 6);
        small.center = Vec3::new(10.0, 0.0, 0.0);
        small.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        small.half_size = Vec3::new(2.0, 1.0, 3.0);
        let mut big = volume([1, 1, 1], 1);
        big.half_size = Vec3::splat(20.0);
        big.probes.key = 2;
        let mut probes = LightProbes::new(&device);
        probes.prepare((&device, &queue), &[big, small], Vec3::ZERO, None);
        assert_eq!(probes.count(), 7);
        // The small box comes first. Its first probe is in its corner cell:
        // a quarter of the way along its own X and a sixth along its Z, so
        // 1 and 2 units from the middle toward their - ends, then turned.
        let first = probes.point(0).unwrap();
        let turned =
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2) * Vec3::new(-1.0, 0.0, -2.0);
        assert!(
            first.abs_diff_eq(Vec3::new(10.0, 0.0, 0.0) + turned, 1e-4),
            "{first}"
        );
        assert!(
            probes.point(6).unwrap().abs_diff_eq(Vec3::ZERO, 1e-4),
            "the big box's one probe"
        );
        assert_eq!(probes.point(7), None);
    }

    /// R18.3: the sky's share is scaled by the sky now over the baked one,
    /// per channel; nothing is added while they match, a channel the baked
    /// sky had none of stays as baked, and the share never goes below none.
    #[test]
    fn the_sky_share_added_follows_the_sky_drawn_now() {
        let baked = Vec3::new(1.0, 0.5, 0.0);
        assert_eq!(sky_added(baked, baked), None);
        assert_eq!(
            sky_added(baked, baked * 1.0005),
            None,
            "too little to matter"
        );
        let added = sky_added(baked, Vec3::new(0.5, 1.0, 3.0)).unwrap();
        assert!(
            added.abs_diff_eq(Vec3::new(-0.5, 1.0, 0.0), 1e-6),
            "{added}"
        );
        assert_eq!(
            sky_added(baked, Vec3::new(-1.0, 0.5, 0.0)),
            Some(Vec3::new(-1.0, 0.0, 0.0)),
            "never below none"
        );
        let mut sky = volume([1, 1, 1], 1);
        sky.probes.sky = Some(crate::ProbeSky {
            band0: [1.0; 3],
            probes: Arc::new(vec![]),
        });
        assert!(!usable(&sky), "a sky share for each probe");
    }

    #[test]
    fn moving_the_camera_probes_copies_each_row_that_stays_to_its_new_place() {
        let [nx, ny, nz] = CAMERA_PROBES;
        // One along +X: each row of 15 comes from one further along.
        let rows = moved_rows(IVec3::X);
        assert_eq!(rows.len() as u32, ny * nz);
        assert!(
            rows.iter()
                .all(|&(from, to, count)| from == to + 1 && count == nx - 1)
        );
        // One down: the bottom layer has nothing below it to come from,
        // and the rest come from the row under where they are now.
        let rows = moved_rows(-IVec3::Y);
        assert_eq!(rows.len() as u32, (ny - 1) * nz);
        assert!(
            rows.iter()
                .all(|&(from, to, count)| to == from + nx && count == nx)
        );
        // Two along -Z and one along -X together.
        let rows = moved_rows(IVec3::new(-1, 0, -2));
        assert_eq!(rows.len() as u32, ny * (nz - 2));
        assert!(
            rows.iter()
                .all(|&(from, to, count)| to == from + 1 + 2 * nx * ny && count == nx - 1)
        );
        // Further than the box: nothing stays.
        assert!(moved_rows(IVec3::new(nx as i32, 0, 0)).is_empty());
        assert!(moved_rows(IVec3::new(0, 0, -(nz as i32))).is_empty());
    }

    #[test]
    fn the_camera_probes_box_is_centred_on_the_spacing_nearest_the_camera() {
        assert_eq!(
            camera_cell(Vec3::new(-8.0, 3.0, 0.0), 3.0),
            IVec3::new(-3, 1, 0)
        );
        assert_eq!(
            camera_cell(Vec3::new(1.4, -1.6, 4.6), 3.0),
            IVec3::new(0, -1, 2)
        );
        assert_eq!(
            camera_cell(Vec3::new(-8.0, 30.0, 0.0), 12.0),
            IVec3::new(-1, 3, 0)
        );
        assert_eq!(camera_cell(Vec3::NAN, 3.0), IVec3::ZERO);
    }

    #[test]
    fn the_camera_brings_coarser_grids_out_to_the_rays_reach() {
        assert_eq!(cascades_for(20.0), 1, "the finest reaches 24 units");
        assert_eq!(cascades_for(50.0), 2);
        assert_eq!(cascades_for(250.0), 3);
        assert_eq!(cascades_for(400.0), 4);
        assert_eq!(cascades_for(5000.0), 4, "no more than there are");
    }

    #[test]
    fn the_cameras_finest_grid_comes_first_and_its_coarser_ones_after_the_bakes() {
        let Some((device, queue)) = crate::renderer::tests::test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut small = volume([2, 1, 3], 6);
        small.center = Vec3::new(100.0, 0.0, 0.0);
        let mut probes = LightProbes::new(&device);
        // 250 units: the grids reaching 24, 96 and 384 units.
        probes.prepare((&device, &queue), &[small], Vec3::ZERO, Some(250.0));
        let (volumes, count) = probes.uniform(Vec3::ONE);
        assert_eq!(count, 4);
        let grid = |i: usize| volumes[i].grid;
        let extent = |i: usize| volumes[i].extent;
        assert_eq!(grid(0), [16, 8, 16, 0]);
        assert_eq!(extent(0), [24.0, 12.0, 24.0, 6.0]);
        assert_eq!(grid(1), [2, 1, 3, 2048], "the bake, after the finest");
        assert_eq!(grid(2), [16, 8, 16, 2054]);
        assert_eq!(
            extent(2),
            [96.0, 48.0, 96.0, 24.0],
            "fading in over two spacings"
        );
        assert_eq!(grid(3), [16, 8, 16, 4102]);
        assert_eq!(extent(3)[0], 384.0);
        assert_eq!(probes.count(), 3 * 2048 + 6);
        assert_eq!(probes.near_count(), 2048 + 6, "the coarser grids are far");
        // Their probes, then `SEEN_ENTRIES` vec4s a probe for their
        // visibility, where it starts.
        let probes_held = 3 * 2048 + 6;
        let seen = (probes_held * SEEN_ENTRIES as usize).div_ceil(4);
        assert_eq!(probes.buffer().size(), buffer_size(probes_held + seen));
        assert_eq!(probes.visibility_first(), 4 * probes_held as u32);
        // The first coarse grid's first probe: half a spacing in from its
        // box's corner.
        let corner = probes.point(2054).unwrap();
        assert!(
            corner.abs_diff_eq(Vec3::new(-90.0, -42.0, -90.0), 1e-3),
            "{corner}"
        );

        // With every grid, they leave room for four bakes.
        let many: Vec<LightProbeVolume> = (0..6)
            .map(|key| {
                let mut v = volume([1, 1, 1], 1);
                v.probes.key = key + 1;
                v
            })
            .collect();
        probes.prepare((&device, &queue), &many, Vec3::ZERO, Some(5000.0));
        assert_eq!(probes.uniform(Vec3::ONE).1 as usize, MAX_VOLUMES);
        assert_eq!(probes.count(), 4 * 2048 + 4);
    }

    #[test]
    fn a_camera_probe_keeps_its_cache_slot_as_its_grid_moves_past_it() {
        let Some((device, queue)) = crate::renderer::tests::test_device() else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut small = volume([2, 1, 3], 6);
        small.center = Vec3::new(100.0, 0.0, 0.0);
        let mut probes = LightProbes::new(&device);
        probes.prepare((&device, &queue), &[small.clone()], Vec3::ZERO, Some(50.0));
        assert_eq!(probes.count(), 2 * 2048 + 6);
        let slots: Vec<u32> = (0..probes.count())
            .map(|index| probes.cache_slot(index).unwrap())
            .collect();
        // Each grid's probes take each of its places once, and the bake's
        // come after all the camera's.
        let mut finest = slots[..2048].to_vec();
        finest.sort_unstable();
        assert_eq!(finest, (0..2048).collect::<Vec<_>>());
        assert_eq!(&slots[2048..2054], &[8192, 8193, 8194, 8195, 8196, 8197]);
        let mut coarser = slots[2054..].to_vec();
        coarser.sort_unstable();
        assert_eq!(coarser, (2048..4096).collect::<Vec<_>>());
        assert_eq!(probes.cache_slot(probes.count()), None);

        // One spacing along +X: each probe still in the box has its place.
        let before: Vec<(Vec3, u32)> = (0..2048)
            .map(|index| (probes.point(index).unwrap(), slots[index as usize]))
            .collect();
        probes.prepare((&device, &queue), &[small], Vec3::X * 3.0, Some(50.0));
        let mut kept = 0;
        for index in 0..2048 {
            let point = probes.point(index).unwrap();
            let slot = probes.cache_slot(index).unwrap();
            if let Some(&(_, was)) = before.iter().find(|(at, _)| at.abs_diff_eq(point, 1e-3)) {
                assert_eq!(slot, was, "the probe at {point} keeps its place");
                kept += 1;
            }
        }
        assert_eq!(kept, 2048 - 128, "all but the row moved into");
    }

    #[test]
    fn a_volume_whose_probes_dont_fill_its_grid_isnt_drawn() {
        assert!(usable(&volume([2, 1, 3], 6)));
        assert!(!usable(&volume([2, 1, 3], 5)));
        assert!(!usable(&volume([0, 1, 1], 0)));
        assert!(!usable(&volume([65, 64, 64], 65 * 64 * 64)), "too many");
        let mut flat = volume([1, 1, 1], 1);
        flat.half_size.y = 0.0;
        assert!(!usable(&flat));
    }
}
