//! Grass layers on the GPU (foliage plan G2, ADR-0053): each
//! [`GrassField`] of the frame's list is placed by a compute pass around
//! the camera (`grass_place.wgsl`) and drawn by indirect draws of its own
//! pipelines (`grass.wgsl`), in the depth and normal prepass and in the
//! scene pass, after the solid items. Nothing is read back.
//!
//! A field keeps, between frames: its ground (an `Rg32Float` texture of
//! the ground's height and how much grows there, sent again only when its
//! [`GrassGround::key`] changes; beside it an `R8Unorm` texture of how
//! far it's mown, one texel when none of it is, and an `R32Float` one of
//! how far it is from the nearest part that keeps grass off, finer than
//! the ground's samples, one texel when no part is near), a uniform, a buffer of placed tufts
//! split into eight buckets (four kinds of tuft, near and far), and the
//! buckets' indirect arguments. Each frame the arguments' counts are
//! zeroed, the placing pass fills the buckets and counts them, and a
//! second tiny pass caps the counts at what each bucket holds. Each bucket
//! is drawn with one `draw_indexed_indirect` over a shared index buffer of
//! every kind's strips, so a layer costs eight draw calls a pass.
//!
//! Blades cast nothing into the shadow maps and aren't in the ray traced
//! scene (plan decision D4): they're shaded by the prepass's ambient
//! occlusion and receive shadows, ray traced ones too, as anything in the
//! prepass does.

use std::collections::HashMap;

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};

use super::culling::Frustum;
use super::gpu::{GRASS_PLACE_SHADER, GRASS_SHADER, shader_module};
use super::{DEPTH_FORMAT, HDR_FORMAT, NORMAL_FORMAT};
use crate::draw_list::{DrawList, GrassGround, GrassLook};
use crate::graphics::GrassReach;

/// Blades a tuft has and quads along each, by bucket (kind × 2, near
/// then far). Must match `tuft_shape` in grass.wgsl.
const SHAPES: [(u32, u32); BUCKETS] = [
    (10, 3),
    (4, 2),
    (6, 4),
    (4, 2),
    (8, 4),
    (3, 2),
    (5, 3),
    (3, 2),
];
/// Grass, weeds, stalks (flowers and seed heads) and dead brush, each near and far.
const BUCKETS: usize = 8;
/// The most tufts each bucket holds. Multiples of 16, so each bucket
/// starts on a 256-byte boundary, as storage bindings' offsets must. A
/// bucket's tufts past its room aren't drawn, and which those are is the
/// placing pass's order, so they go all over the view: the stalks' room
/// (flowers and seed heads) was 32,768 until later on 2026-12-29, and the
/// Wildflowers preset drew a few flowers spread thin whatever its share.
const CAPACITIES: [u32; BUCKETS] = [
    131_072, 131_072, 32_768, 32_768, 98_304, 65_536, 32_768, 32_768,
];
/// Bytes per placed tuft (`Tuft` in grass_field.wgsl).
const TUFT_BYTES: u64 = 16;
/// Bytes per bucket's indirect arguments (`DrawArgs` in grass_place.wgsl).
const ARGS_BYTES: u64 = 20;
/// Units a side of a tile, one workgroup of the placing pass.
const TILE: f32 = 8.0;
/// A field not drawn for this many frames is dropped.
const KEEP_FRAMES: u64 = 120;

/// Must match `GrassField` in grass_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct FieldUniform {
    grid: [f32; 4],
    samples: [f32; 4],
    shape: [f32; 4],
    form: [f32; 4],
    look: [f32; 4],
    species: [f32; 4],
    root_color: [f32; 4],
    tip_color: [f32; 4],
    dry_color: [f32; 4],
    flower_color: [f32; 4],
    eye: [f32; 4],
    tiles: [f32; 4],
    reach: [f32; 4],
    lawn_root: [f32; 4],
    lawn_tip: [f32; 4],
    planes: [[f32; 4]; 6],
    bases: [[u32; 4]; 2],
    capacities: [[u32; 4]; 2],
}

/// Where each bucket starts in the tufts buffer, in tufts.
fn bases() -> [u32; BUCKETS] {
    let mut bases = [0; BUCKETS];
    for bucket in 1..BUCKETS {
        bases[bucket] = bases[bucket - 1] + CAPACITIES[bucket - 1];
    }
    bases
}

/// Each bucket's strips as triangles: a quad between each row of corners
/// along each blade, two corners (its sides) to a row. One run of indices
/// per bucket, one after another; and where each starts and how long.
fn shape_indices() -> (Vec<u32>, [(u32, u32); BUCKETS]) {
    let mut indices = Vec::new();
    let mut ranges = [(0, 0); BUCKETS];
    for (bucket, &(blades, rows)) in SHAPES.iter().enumerate() {
        let first = indices.len() as u32;
        let corners = (rows + 1) * 2;
        for blade in 0..blades {
            for row in 0..rows {
                let a = blade * corners + row * 2;
                indices.extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
        ranges[bucket] = (first, indices.len() as u32 - first);
    }
    (indices, ranges)
}

/// The distance every tuft of a layer reaching `max_distance` units is
/// drawn to, before they start thinning out (`level_reach` in
/// grass_place.wgsl), at the Grass Detail setting's `share` of it
/// ([`GrassReach::full`](crate::graphics::GrassReach)). Every preset drew
/// to 0.16 of it, 8 to 32 units, until 2026-12-04, when grass thinned out
/// so close that the ground showed through it a few steps away.
pub(super) fn full_distance(max_distance: f32, share: f32) -> f32 {
    // Between 8 and 32 units at 0.16, and as much more or less at others.
    let scale = share / 0.16;
    (max_distance * share).clamp(8.0 * scale, 32.0 * scale)
}

/// `color` (sRGB) in linear light, made `saturation` as strong (1 as it
/// is, 0 grey) and `brightness` as bright, with `w` after it.
pub(super) fn toned(color: [f32; 3], saturation: f32, brightness: f32, w: f32) -> [f32; 4] {
    let l = super::lighting::linear_color(color);
    let grey = l.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let c = (Vec3::splat(grey) + (l - grey) * saturation.clamp(0.0, 2.0)).max(Vec3::ZERO)
        * brightness.max(0.0);
    [c.x, c.y, c.z, w]
}

/// A lawn's own colours (sRGB), which grass mown short enough to be one
/// takes in place of its layer's (`grass_lawn` in grass_field.wgsl): the
/// mid green of a lawn in the sun, a little olive and grey (photos of
/// park lawns are hue 60 to 85, about half saturated: the brighter green
/// before read as neon), its short blades' tips over their darker feet.
/// The layer's Saturation, Brightness, Dryness and the time of year change
/// it as they do its own.
pub(super) const LAWN_ROOT_COLOR: [f32; 3] = [0.29, 0.35, 0.14];
pub(super) const LAWN_TIP_COLOR: [f32; 3] = [0.48, 0.57, 0.25];

/// `look` with the lawn's colours in place of its own.
pub(super) fn as_lawn(look: &GrassLook) -> GrassLook {
    GrassLook {
        root_color: LAWN_ROOT_COLOR,
        tip_color: LAWN_TIP_COLOR,
        ..*look
    }
}

/// The straw the time of year dries toward, at the brightness of the
/// layer's own `dry` straw `own` (linear): its own colour in summer, and as
/// the year dries (`dry`, 0 to 1) more and more the season's straw
/// (`SEASON_STRAW` in lighting.wgsl), so a layer whose own straw is olive
/// still browns. Until 2026-12-15 Overgrown Street's olive DryColor left
/// autumn's grass (its dead blades, thatch and tips) reading green.
pub(super) fn seasoned_straw(own: [f32; 3], dry: f32) -> [f32; 3] {
    const SEASON_STRAW: [f32; 3] = [0.42, 0.33, 0.15];
    let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let scale = luminance(own) / luminance(SEASON_STRAW);
    let share = (dry / 0.5).clamp(0.0, 1.0);
    std::array::from_fn(|i| own[i] + (SEASON_STRAW[i] * scale - own[i]) * share)
}

/// The uniform for `look` on `ground`, seen from `eye` through `frustum`,
/// with the tiles the placing pass walks: the first (world tile numbers)
/// and how many along X and Z, or `None` when none is within reach.
/// `season` is the time of year's turned, bare, dry and fresh (each 0 to
/// 1, `Season::uniform`): dry takes the grass that far from its own
/// dryness toward all dry and, in patches, its living blades toward straw;
/// fresh lightens them toward spring's green (`seasoned_grass`).
/// A ground's edge where no part is near: as far as can be. Must match
/// `GRASS_NO_EDGE` in grass_field.wgsl.
const NO_EDGE: f32 = 1.0e6;

/// The size of `ground`'s edge texture ([`GrassGround::edge`]): its own
/// finer grid, or one texel when no part is near.
fn edge_size(ground: &GrassGround) -> (u32, u32) {
    let split = ground.edge_split.max(1);
    let size = (
        ground.samples_x.saturating_sub(1) * split + 1,
        ground.samples_z.saturating_sub(1) * split + 1,
    );
    if ground.edge.len() >= (size.0 * size.1) as usize {
        size
    } else {
        (1, 1)
    }
}

fn field_uniform(
    ground: &GrassGround,
    look: &GrassLook,
    eye: Vec3,
    frustum: &Frustum,
    reach: GrassReach,
    season: [f32; 4],
) -> Option<(FieldUniform, [u32; 2])> {
    let [_, _, dry, fresh] = season.map(|value| value.clamp(0.0, 1.0));
    let max_distance = (look.max_distance * reach.farthest).max(1.0);
    let density = look.density.clamp(0.05, 64.0);
    let step = 1.0 / density.sqrt();
    let full = full_distance(max_distance, reach.full);
    let low = glam::Vec2::from(ground.origin);
    let span = glam::Vec2::new(
        ground.samples_x.saturating_sub(1) as f32 * ground.cell[0],
        ground.samples_z.saturating_sub(1) as f32 * ground.cell[1],
    );
    let high = low + span;
    let near = glam::Vec2::new(eye.x, eye.z);
    let from = (near - max_distance).max(low);
    let to = (near + max_distance).min(high);
    if from.x > to.x || from.y > to.y {
        return None;
    }
    let first = (from / TILE).floor();
    let last = (to / TILE).floor();
    let counts = [(last.x - first.x) as u32 + 1, (last.y - first.y) as u32 + 1];
    let linear = |c: [f32; 3], w: f32| toned(c, look.saturation, look.brightness, w);
    // Straw and flowers keep more of their own colour: toned like the
    // green, the dry grass went grey-green and read as green (2026-12-04).
    let kept = 1.0 - (1.0 - look.saturation) * 0.4;
    let straw = |c: [f32; 3], w: f32| toned(c, kept, look.brightness, w);
    let bases = bases();
    let quads = |values: [u32; BUCKETS]| {
        [
            [values[0], values[1], values[2], values[3]],
            [values[4], values[5], values[6], values[7]],
        ]
    };
    let uniform = FieldUniform {
        grid: [
            ground.origin[0],
            ground.origin[1],
            ground.cell[0],
            ground.cell[1],
        ],
        samples: [
            ground.samples_x as f32,
            ground.samples_z as f32,
            ground.height_range[0],
            ground.height_range[1],
        ],
        shape: [
            look.blade_height.max(0.01),
            look.blade_width.max(0.002),
            density,
            max_distance,
        ],
        form: [
            look.clumping.clamp(0.0, 1.0),
            look.clump_size.max(0.5),
            look.lean.clamp(0.0, 1.0),
            look.curvature.clamp(0.0, 1.0),
        ],
        look: [
            look.wind_response.max(0.0),
            look.color_variation.clamp(0.0, 1.0),
            {
                let own = look.dryness.clamp(0.0, 1.0);
                own + (1.0 - own) * dry
            },
            look.translucency.clamp(0.0, 1.0),
        ],
        species: [
            look.weeds.clamp(0.0, 1.0),
            look.flowers.clamp(0.0, 1.0),
            look.seed_heads.clamp(0.0, 1.0),
            look.dead_brush.clamp(0.0, 1.0),
        ],
        root_color: linear(look.root_color, (look.seed & 0xff_ffff) as f32),
        tip_color: linear(look.tip_color, full),
        dry_color: straw(seasoned_straw(look.dry_color, dry), step),
        flower_color: straw(look.flower_color, full * 0.9),
        eye: [eye.x, eye.y, eye.z, TILE],
        tiles: [first.x, first.y, counts[0] as f32, counts[1] as f32],
        reach: [reach.widen, dry, fresh, look.lawn.clamp(0.0, 1.0)],
        lawn_root: linear(LAWN_ROOT_COLOR, f32::from(u8::from(look.mowing_stripes))),
        lawn_tip: linear(LAWN_TIP_COLOR, look.stripe_angle.to_radians()),
        planes: frustum.planes().map(|plane| plane.to_array()),
        bases: quads(bases),
        capacities: quads(CAPACITIES),
    };
    Some((uniform, counts))
}

/// One field's GPU copies.
struct Kept {
    ground_key: u64,
    ground_size: (u32, u32),
    _ground: wgpu::Texture,
    /// How far it's mown: the ground's size, or one texel for none.
    mown_size: (u32, u32),
    _mown: wgpu::Texture,
    /// How far it is from the nearest part: its own grid, or one texel for
    /// none.
    edge_size: (u32, u32),
    _edge: wgpu::Texture,
    /// Its placed tufts, bucket after bucket (`bases`).
    _tufts: wgpu::Buffer,
    uniform: wgpu::Buffer,
    draws: wgpu::Buffer,
    place_group: wgpu::BindGroup,
    draw_groups: Vec<wgpu::BindGroup>,
    /// Tiles to walk this frame (0 when there's nothing within reach).
    tiles: [u32; 2],
    drawn_frame: u64,
}

pub(super) struct GrassPass {
    place_layout: wgpu::BindGroupLayout,
    draw_layout: wgpu::BindGroupLayout,
    place: wgpu::ComputePipeline,
    cap: wgpu::ComputePipeline,
    /// The prepass's and the scene pass's pipelines, made the first time
    /// a field is drawn; the scene's (its depth, then its colour) for its
    /// number of samples a pixel.
    prepass: Option<wgpu::RenderPipeline>,
    scene: Option<(u32, wgpu::RenderPipeline, wgpu::RenderPipeline)>,
    indices: wgpu::Buffer,
    ranges: [(u32, u32); BUCKETS],
    kept: HashMap<u64, Kept>,
    /// This frame's fields, in the list's order.
    order: Vec<u64>,
    frame: u64,
}

impl GrassPass {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        use wgpu::util::DeviceExt;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let storage = |read_only| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let compute = wgpu::ShaderStages::COMPUTE;
        let place_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass placing"),
            entries: &[
                entry(0, compute, uniform),
                entry(
                    1,
                    compute,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(2, compute, storage(false)),
                entry(3, compute, storage(false)),
                entry(
                    4,
                    compute,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                // How far from the nearest part that keeps grass off.
                entry(
                    5,
                    compute,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass drawing"),
            entries: &[
                entry(
                    0,
                    wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    uniform,
                ),
                entry(1, wgpu::ShaderStages::VERTEX, storage(true)),
                // How far it's mown, which makes mown grass a lawn, and
                // where it grows, whose edge a lawn's blades lean over.
                entry(
                    2,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    3,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                // And how far from the nearest part: no blade's foot under
                // one, and a lawn's lean out over its edge.
                entry(
                    4,
                    wgpu::ShaderStages::VERTEX,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let module = shader_module(device, "grass placing", GRASS_PLACE_SHADER);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grass placing"),
            bind_group_layouts: &[Some(&place_layout)],
            immediate_size: 0,
        });
        let compute_pipeline = |entry_point| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            })
        };
        let place = compute_pipeline("grass_place");
        let cap = compute_pipeline("grass_cap");
        let (indices, ranges) = shape_indices();
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("grass strips"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            place_layout,
            draw_layout,
            place,
            cap,
            prepass: None,
            scene: None,
            indices,
            ranges,
            kept: HashMap::new(),
            order: Vec::new(),
            frame: 0,
        }
    }

    /// A pass with its prepass's and scene pass's pipelines made, for a
    /// scene pass of `samples` a pixel: as [`Warming`] makes it.
    fn ready(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout, samples: u32) -> Self {
        let mut pass = Self::new(device);
        pass.prepass = Some(pass.pipeline(device, frame_layout, Drawn::Prepass, 1));
        pass.scene = Some((
            samples,
            pass.pipeline(device, frame_layout, Drawn::SceneDepth, samples),
            pass.pipeline(device, frame_layout, Drawn::Scene, samples),
        ));
        pass
    }

    /// GPU bytes kept for fields.
    pub(super) fn bytes(&self) -> u64 {
        let tufts = u64::from(CAPACITIES.iter().sum::<u32>()) * TUFT_BYTES;
        self.kept
            .values()
            .map(|kept| {
                let (ground, mown, edge) = (kept.ground_size, kept.mown_size, kept.edge_size);
                u64::from(ground.0) * u64::from(ground.1) * 8
                    + u64::from(mown.0) * u64::from(mown.1)
                    + u64::from(edge.0) * u64::from(edge.1) * 4
                    + tufts
            })
            .sum()
    }

    /// Readies the list's fields for this frame, seen through `view_proj`
    /// (unjittered) from `eye`: their ground uploaded when it changed,
    /// their uniforms and their counts zeroed. `frame_layout` is the
    /// frame's bindings and `samples` the scene pass's samples a pixel,
    /// for the pipelines.
    pub(super) fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        list: &DrawList,
        view_proj: Mat4,
        frame_layout: &wgpu::BindGroupLayout,
        samples: u32,
        reach: GrassReach,
    ) {
        self.frame += 1;
        self.order.clear();
        if list.grass.is_empty() {
            let frame = self.frame;
            self.kept
                .retain(|_, kept| frame - kept.drawn_frame < KEEP_FRAMES);
            return;
        }
        let frustum = Frustum::of(view_proj);
        let eye = list.camera.position;
        let season = list.season.uniform(list.weather.snow);
        for field in &list.grass {
            let Some((uniform, tiles)) =
                field_uniform(&field.ground, &field.look, eye, &frustum, reach, season)
            else {
                continue;
            };
            if self.order.contains(&field.id) {
                continue;
            }
            let size = (field.ground.samples_x, field.ground.samples_z);
            if size.0 < 2 || size.1 < 2 || field.ground.samples.len() < (size.0 * size.1) as usize {
                continue;
            }
            let mown = &field.ground.mown;
            let mown_size = if mown.len() >= (size.0 * size.1) as usize {
                size
            } else {
                (1, 1)
            };
            let edge_size = edge_size(&field.ground);
            let stale = self.kept.get(&field.id).is_none_or(|kept| {
                kept.ground_size != size
                    || kept.mown_size != mown_size
                    || kept.edge_size != edge_size
            });
            if stale {
                let kept = self.make(device, size, mown_size, edge_size);
                self.kept.insert(field.id, kept);
            }
            let kept = self.kept.get_mut(&field.id).expect("made above");
            if kept.ground_key != field.ground.key || stale {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &kept._ground,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&field.ground.samples[..(size.0 * size.1) as usize]),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(size.0 * 8),
                        rows_per_image: Some(size.1),
                    },
                    wgpu::Extent3d {
                        width: size.0,
                        height: size.1,
                        depth_or_array_layers: 1,
                    },
                );
                let none = [0u8];
                let cut = if mown_size == size {
                    &mown[..(size.0 * size.1) as usize]
                } else {
                    &none[..]
                };
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &kept._mown,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    cut,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(mown_size.0),
                        rows_per_image: Some(mown_size.1),
                    },
                    wgpu::Extent3d {
                        width: mown_size.0,
                        height: mown_size.1,
                        depth_or_array_layers: 1,
                    },
                );
                let far = [NO_EDGE];
                let edge = if edge_size == (1, 1) {
                    &far[..]
                } else {
                    &field.ground.edge[..(edge_size.0 * edge_size.1) as usize]
                };
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &kept._edge,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(edge),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(edge_size.0 * 4),
                        rows_per_image: Some(edge_size.1),
                    },
                    wgpu::Extent3d {
                        width: edge_size.0,
                        height: edge_size.1,
                        depth_or_array_layers: 1,
                    },
                );
                kept.ground_key = field.ground.key;
            }
            queue.write_buffer(&kept.uniform, 0, bytemuck::bytes_of(&uniform));
            let mut args = [0u32; BUCKETS * 5];
            for (bucket, &(first, count)) in self.ranges.iter().enumerate() {
                args[bucket * 5] = count;
                args[bucket * 5 + 2] = first;
            }
            queue.write_buffer(&kept.draws, 0, bytemuck::cast_slice(&args));
            kept.tiles = tiles;
            kept.drawn_frame = self.frame;
            self.order.push(field.id);
        }
        let frame = self.frame;
        self.kept
            .retain(|_, kept| frame - kept.drawn_frame < KEEP_FRAMES);
        if self.order.is_empty() {
            return;
        }
        if self.prepass.is_none() {
            self.prepass = Some(self.pipeline(device, frame_layout, Drawn::Prepass, 1));
        }
        if self
            .scene
            .as_ref()
            .is_none_or(|(made, ..)| *made != samples)
        {
            self.scene = Some((
                samples,
                self.pipeline(device, frame_layout, Drawn::SceneDepth, samples),
                self.pipeline(device, frame_layout, Drawn::Scene, samples),
            ));
        }
    }

    /// A field's buffers and bind groups, for ground `size` samples and
    /// how far it's mown in `mown_size` texels and how far from the nearest
    /// part in `edge_size`.
    fn make(
        &self,
        device: &wgpu::Device,
        size: (u32, u32),
        mown_size: (u32, u32),
        edge_size: (u32, u32),
    ) -> Kept {
        let ground = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grass ground"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = ground.create_view(&wgpu::TextureViewDescriptor::default());
        let mown = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grass mown"),
            size: wgpu::Extent3d {
                width: mown_size.0,
                height: mown_size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mown_view = mown.create_view(&wgpu::TextureViewDescriptor::default());
        let edge = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grass edge"),
            size: wgpu::Extent3d {
                width: edge_size.0,
                height: edge_size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let edge_view = edge.create_view(&wgpu::TextureViewDescriptor::default());
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass field"),
            size: size_of::<FieldUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let total: u32 = CAPACITIES.iter().sum();
        let tufts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass tufts"),
            size: u64::from(total) * TUFT_BYTES,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let draws = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grass draws"),
            size: BUCKETS as u64 * ARGS_BYTES,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let place_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass placing"),
            layout: &self.place_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: tufts.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: draws.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&mown_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&edge_view),
                },
            ],
        });
        let bases = bases();
        let draw_groups = (0..BUCKETS)
            .map(|bucket| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("grass bucket"),
                    layout: &self.draw_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &tufts,
                                offset: u64::from(bases[bucket]) * TUFT_BYTES,
                                size: wgpu::BufferSize::new(
                                    u64::from(CAPACITIES[bucket]) * TUFT_BYTES,
                                ),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&mown_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(&edge_view),
                        },
                    ],
                })
            })
            .collect();
        Kept {
            ground_key: 0,
            ground_size: size,
            _ground: ground,
            mown_size,
            _mown: mown,
            edge_size,
            _edge: edge,
            _tufts: tufts,
            uniform,
            draws,
            place_group,
            draw_groups,
            tiles: [0, 0],
            drawn_frame: self.frame,
        }
    }

    /// The prepass's pipeline (one sample a pixel) or one of the scene
    /// pass's (`samples` a pixel).
    fn pipeline(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        drawn: Drawn,
        samples: u32,
    ) -> wgpu::RenderPipeline {
        let prepass = drawn == Drawn::Prepass;
        let module = shader_module(device, "grass", GRASS_SHADER);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grass"),
            bind_group_layouts: &[Some(frame_layout), None, Some(&self.draw_layout)],
            immediate_size: 0,
        });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(match drawn {
                Drawn::Prepass => "grass prepass",
                Drawn::SceneDepth => "grass depth",
                Drawn::Scene => "grass",
            }),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_grass"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                // Blades are seen from both sides.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                // The scene's colour is lit only where its depth is the
                // nearest blade's: drawn just before, or the prepass's a
                // step farther (renderer/depth_start.rs), so a blade
                // behind another is never lit.
                depth_compare: Some(if drawn == Drawn::Scene {
                    super::NEARER_OR_SAME
                } else {
                    super::NEARER
                }),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(match drawn {
                    Drawn::Prepass => "fs_grass_prepass",
                    Drawn::SceneDepth => "fs_grass_depth",
                    Drawn::Scene => "fs_grass",
                }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: if prepass { NORMAL_FORMAT } else { HDR_FORMAT },
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: if drawn == Drawn::SceneDepth {
                        wgpu::ColorWrites::empty()
                    } else {
                        wgpu::ColorWrites::ALL
                    },
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        })
    }

    /// Whether both passes' pipelines are made.
    #[cfg(test)]
    pub(super) fn has_pipelines(&self) -> bool {
        self.prepass.is_some() && self.scene.is_some()
    }

    /// Whether this frame has fields to place and draw: the pass is kept
    /// between terrains' grass, with none.
    pub(super) fn drawing(&self) -> bool {
        !self.order.is_empty()
    }

    /// Places this frame's fields' tufts: before the prepass.
    pub(super) fn place(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.order.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("grass"),
            timestamp_writes: None,
        });
        for id in &self.order {
            let kept = &self.kept[id];
            pass.set_bind_group(0, &kept.place_group, &[]);
            pass.set_pipeline(&self.place);
            pass.dispatch_workgroups(kept.tiles[0], kept.tiles[1], 1);
            pass.set_pipeline(&self.cap);
            pass.dispatch_workgroups(1, 1, 1);
        }
    }

    /// Draws this frame's fields into `pass` (the prepass when `prepass`),
    /// whose frame bindings are bound already. Returns the draw calls.
    /// Draws the fields into the prepass (`Drawn::Prepass`), or the
    /// scene pass's colour (`Drawn::Scene`). In the scene pass, with
    /// `depth_first` (its depth didn't start from the prepass's), their
    /// depth is drawn first, so each pixel is lit once, for its nearest
    /// blade. Returns the draws made.
    pub(super) fn draw(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        drawn: Drawn,
        depth_first: bool,
    ) -> u32 {
        if self.order.is_empty() {
            return 0;
        }
        let mut draws = 0;
        match drawn {
            Drawn::Prepass => {
                if let Some(pipeline) = &self.prepass {
                    draws += self.draw_with(pass, pipeline);
                }
            }
            Drawn::Scene | Drawn::SceneDepth => {
                if let Some((_, depth, color)) = &self.scene {
                    if depth_first {
                        draws += self.draw_with(pass, depth);
                    }
                    draws += self.draw_with(pass, color);
                }
            }
        }
        draws
    }

    fn draw_with(&self, pass: &mut wgpu::RenderPass<'_>, pipeline: &wgpu::RenderPipeline) -> u32 {
        pass.set_pipeline(pipeline);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut draws = 0;
        for id in &self.order {
            let kept = &self.kept[id];
            for bucket in NEAR_FIRST {
                pass.set_bind_group(2, &kept.draw_groups[bucket], &[]);
                pass.draw_indexed_indirect(&kept.draws, bucket as u64 * ARGS_BYTES);
                draws += 1;
            }
        }
        draws
    }
}

/// A grass pass being made on a thread of its own, before any grass is
/// drawn: the renderer starts it as soon as it draws a terrain, so the
/// first grass stroke doesn't wait for its pipelines (1.75 s on a first
/// launch's empty shader cache, the terrain tools' timing on the PC,
/// 2026-12-29). Built quietly (`gpu::build_quietly`), so it doesn't
/// slow a build the frame is waiting for.
pub(super) struct Warming(std::sync::mpsc::Receiver<Box<GrassPass>>, web_time::Instant);

impl Warming {
    /// Starts making the pass for a scene pass of `samples` a pixel; `None`
    /// where a thread can't be started (a web page).
    pub(super) fn start(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        samples: u32,
    ) -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (device, frame_layout, samples);
            None
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (sender, made) = std::sync::mpsc::channel();
            let (device, frame_layout) = (device.clone(), frame_layout.clone());
            std::thread::Builder::new()
                .name("grass pipelines".to_owned())
                .spawn(move || {
                    let pass = super::gpu::build_quietly(|| {
                        GrassPass::ready(&device, &frame_layout, samples)
                    });
                    let _ = sender.send(Box::new(pass));
                })
                .ok()?;
            Some(Self(made, web_time::Instant::now()))
        }
    }

    /// The pass once it's made (`Some(None)` if its thread gave up), or
    /// `None` while it's still being made.
    pub(super) fn take(&self) -> Option<Option<Box<GrassPass>>> {
        match self.0.try_recv() {
            Ok(pass) => {
                log::info!(
                    "grass: its pipelines were made in the background in {:.2} s",
                    self.1.elapsed().as_secs_f64()
                );
                Some(Some(pass))
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
        }
    }
}

/// Which of the grass's pipelines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Drawn {
    /// The depth and normal prepass.
    Prepass,
    /// The scene pass's depth alone, before its colour.
    SceneDepth,
    /// The scene pass's colour.
    Scene,
}

/// The buckets in the order they're drawn: every near shape (even
/// buckets) before the far ones, so more of what's behind fails the depth
/// test before it's lit.
const NEAR_FIRST: [usize; BUCKETS] = [0, 2, 4, 6, 1, 3, 5, 7];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaders_are_valid() {
        for source in [GRASS_SHADER, GRASS_PLACE_SHADER] {
            use wgpu::naga;
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|err| panic!("{}", err.emit_to_string(source)));
        }
    }

    #[test]
    fn colors_are_toned_round_their_own_grey() {
        let green = [0.42, 0.52, 0.2];
        let linear = super::super::lighting::linear_color(green);
        let same = toned(green, 1.0, 1.0, 7.0);
        assert_eq!(same, [linear.x, linear.y, linear.z, 7.0]);
        let grey = toned(green, 0.0, 1.0, 0.0);
        assert!((grey[0] - grey[1]).abs() < 1e-6 && (grey[1] - grey[2]).abs() < 1e-6);
        let calmer = toned(green, 0.75, 1.0, 0.0);
        assert!(calmer[1] - calmer[2] < linear.y - linear.z);
        let darker = toned(green, 1.0, 0.5, 0.0);
        assert!((darker[1] - linear.y * 0.5).abs() < 1e-6);
    }

    #[test]
    fn every_bucket_starts_where_storage_bindings_may() {
        for base in bases() {
            assert_eq!(u64::from(base) * TUFT_BYTES % 256, 0);
        }
    }

    #[test]
    fn the_uniform_matches_the_shaders_layout() {
        // 15 vec4s of floats, 6 planes, then 4 vec4s of words.
        assert_eq!(size_of::<FieldUniform>(), 25 * 16);
    }

    #[test]
    fn every_bucket_is_drawn_once_near_shapes_first() {
        let mut seen = NEAR_FIRST.to_vec();
        seen.sort();
        assert_eq!(seen, (0..BUCKETS).collect::<Vec<_>>());
        assert!(
            NEAR_FIRST[..BUCKETS / 2]
                .iter()
                .all(|bucket| bucket % 2 == 0)
        );
    }

    #[test]
    fn each_bucket_indexes_only_its_own_corners() {
        let (indices, ranges) = shape_indices();
        for (bucket, &(first, count)) in ranges.iter().enumerate() {
            let (blades, rows) = SHAPES[bucket];
            assert_eq!(count, blades * rows * 6);
            let most = indices[first as usize..(first + count) as usize]
                .iter()
                .max()
                .copied();
            assert_eq!(most, Some(blades * (rows + 1) * 2 - 1));
        }
    }

    #[test]
    fn the_seasons_straw_takes_over_an_olive_layers_own_as_the_year_dries() {
        let olive = [0.36, 0.4, 0.2];
        assert_eq!(
            seasoned_straw(olive, 0.0),
            olive,
            "summer keeps the layer's own"
        );
        let autumn = seasoned_straw(olive, 0.65);
        assert!(autumn[0] > autumn[1], "autumn's straw is warm: {autumn:?}");
        let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        assert!(
            (luminance(autumn) - luminance(olive)).abs() < 1e-4,
            "as bright as the layer's own"
        );
    }

    #[test]
    fn nothing_is_placed_when_the_ground_is_out_of_reach() {
        let ground = GrassGround {
            key: 1,
            samples_x: 3,
            samples_z: 3,
            origin: [0.0, 0.0],
            cell: [4.0, 4.0],
            height_range: [0.0, 0.0],
            samples: vec![[0.0, 1.0]; 9],
            mown: Vec::new(),
            edge: Vec::new(),
            edge_split: 1,
        };
        let look = GrassLook {
            max_distance: 50.0,
            ..GrassLook::default()
        };
        let camera = crate::Camera {
            position: Vec3::new(4.0, 2.0, 4.0),
            look_at: Vec3::new(8.0, 0.0, 8.0),
            fov_y_degrees: 60.0,
        };
        let frustum = Frustum::of(super::super::lighting::camera_view_projection(&camera, 1.0));
        let reach = crate::graphics::GrassDetail::Ultra.reach();
        let near = field_uniform(
            &ground,
            &look,
            Vec3::new(4.0, 2.0, 4.0),
            &frustum,
            reach,
            [0.0; 4],
        );
        assert!(near.is_some());
        let far = field_uniform(
            &ground,
            &look,
            Vec3::new(400.0, 2.0, 4.0),
            &frustum,
            reach,
            [0.0; 4],
        );
        assert!(far.is_none());
    }
}
