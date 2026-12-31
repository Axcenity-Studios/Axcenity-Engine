//! The ground under a terrain's grass layers as it looks from afar
//! (`under_grass` in terrain.wgsl).
//!
//! Grass is drawn only round the camera and thins out with distance
//! (grass_place.wgsl), and its blades are darker and greener than most
//! ground textures under them, so where it ended the ground went a step
//! lighter: from up high a dark patch with a hard edge that moved with the
//! camera (Overgrown Street, Paul 2026-12-24). So the ground where grass
//! grows takes on the grass's own colour, more of it as the grass thins
//! out, and all of it past where the grass ends: a field reads as grass at
//! every distance.
//!
//! Each terrain's layers' ground (where each grows, [`GrassGround`]) goes
//! up once as one texture, a channel a layer (four at most), with its
//! mipmaps, and is made again only when a layer's ground changes. Each
//! layer's colour from afar and its reach go in the terrain's uniform
//! ([`GrassFarRaw`]), since the time of year and the graphics settings
//! change them.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use bytemuck::{Pod, Zeroable};

use crate::draw_list::{GrassField, GrassGround, GrassLook};
use crate::graphics::GrassReach;

use super::gpu::mip_levels;
use super::grass::{as_lawn, full_distance, seasoned_straw, toned};
use super::{Cached, Counted, GpuBytes};

/// The most grass layers of one terrain its ground takes the colour of.
/// Must match `grass` in terrain.wgsl.
pub(super) const GRASS_LAYERS: usize = 4;

/// A grass layer as the ground under it reads it. Must match `GrassFar` in
/// terrain.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub(super) struct GrassFarRaw {
    /// The grass's colour seen from afar (linear, lit as ground), and how
    /// fast it hides the ground as more of it grows ([`far_hiding`]'s x).
    pub(super) color: [f32; 4],
    /// x: the distance it starts to thin out at, y: where it's all gone,
    /// z: how much its ground takes of the meadow's patches (its
    /// `ColorVariation`), w: the most of the ground it hides
    /// ([`far_hiding`]'s y).
    pub(super) reach: [f32; 4],
}

/// A terrain's grass as its uniform holds it: the layers, then the world
/// X and Z to texture coordinates (`u = x * place.x + place.z`, `v = z *
/// place.y + place.w`); all 0 for none.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct GrassUnder {
    pub(super) layers: [GrassFarRaw; GRASS_LAYERS],
    pub(super) place: [f32; 4],
}

/// How much of a blade's colour from root to tip shows from afar: mostly
/// the upper part, which hides the rest (the blade's own gradient is
/// `mix(root, tip, pow(t, 0.8))`, grass.wgsl).
const FAR_TIP: f32 = 0.65;
/// How much lighter and yellower a living blade's tip is than its layer's
/// `TipColor`. Must match `GRASS_TIP_LIGHT` in grass.wgsl.
const TIP_LIGHT: [f32; 3] = [1.12, 1.1, 0.9];
/// How far a grass blade's foot is lifted from its root colour toward its
/// tip's. Must match `GRASS_ROOT_LIFT` in grass.wgsl.
const ROOT_LIFT: f32 = 0.35;
/// How dark grass seen from afar is against its blades' own colour, and
/// the colour a field's far tufts take on (`GRASS_FIELD_FAR_SHADE` in
/// grass.wgsl must match it): the
/// blades shade one another and the ground between them (`grass_cover_light`,
/// down to half the sky at the foot), and lit as leaves from above. Measured
/// on Overgrown Street's high street view with its exposure held (PC,
/// 2026-12-24): of 0.72, 0.6, 0.5 and 0.4, 0.6 left the ground's brightness
/// the flattest from the grass out past it (spread 0.16 against 0.26 on
/// main), and below 0.5 the ground just past the grass read as a darker band.
const FAR_SHADE: f32 = 0.68;
/// How much of its own hue grass seen from afar takes again, as the light
/// deep in its blades does (`GRASS_DEEP_GREEN` in grass.wgsl), for about
/// half of the grass's depth; must match `GRASS_FIELD_DEEP_GREEN` there.
/// Raised with `FAR_SHADE` (from 0.6, with none of it) on 2026-12-29, when
/// the blades stopped taking a tree crown's shade too: from 14 m up a new
/// project's meadow was a dull, bluer olive than its blades.
const FAR_DEEP_GREEN: f32 = 0.35;
/// How much of the ground a layer hides for each unit of its blades' area
/// over a square unit of ground (`Density` × 6 blades × `BladeWidth` ×
/// `BladeHeight`, half facing up).
const FAR_COVER: f32 = 6.0;
/// How much less of the ground a layer gathered into clumps (`Clumping` 1)
/// hides than an even one: from afar the clumps' blades, spread wide,
/// hide most of the ground between them too.
const FAR_CLUMPS: f32 = 0.2;
/// Where the ground starts taking on the grass's colour from afar and where
/// it has all of it, as shares of where the grass ends: from where the
/// grass's thicker levels of tufts have gone. Nearer, the grass itself
/// darkens its ground, and tinting the ground showing between its blades
/// too only darkened it more (Overgrown Street's high view, PC 2026-12-24:
/// starting at 0.35, the ground in the grass darkened as fast as past it,
/// at every shade); there the grass's colour covers most of the ground
/// between its tufts instead (`GRASS_NEAR_COVER` in terrain.wgsl).
const TINT_FROM: [f32; 2] = [0.65, 0.85];

/// The share of the year's dryness (`Season::uniform`'s z) the grass's
/// blades are dried by on average (`grass_season_dry` in grass.wgsl: its
/// drifts and each blade's own pick, at their middles).
const SEASON_DRY_MEAN: f32 = 0.9;

/// `color` at the luminance of `like` times `brightness` (lighting.wgsl's
/// `season_colour`).
fn season_colour(color: [f32; 3], like: [f32; 3], brightness: f32) -> [f32; 3] {
    let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let scale = luminance(like) * brightness / luminance(color).max(1e-4);
    color.map(|c| c * scale)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A living blade's `color` (linear) dried `dry` and freshened `fresh` by
/// the time of year, its root (`root` 1) or tip (0), toward `straw`: what
/// `seasoned_grass` in grass.wgsl does at the middle of its drifts.
fn seasoned(color: [f32; 3], dry: f32, fresh: f32, root: f32, straw: [f32; 3]) -> [f32; 3] {
    // lighting.wgsl's SEASON_FRESH, SEASON_BRIGHTNESS.z and SEASON_STRAW;
    // grass.wgsl's GRASS_SEASON_FRESH, GRASS_SEASON_STRAW, GRASS_SEASON_DRY.
    const SEASON_FRESH: [f32; 3] = [0.42, 0.6, 0.1];
    const SEASON_STRAW: [f32; 3] = [0.42, 0.33, 0.15];
    let spring = mix(
        color,
        season_colour(SEASON_FRESH, color, 1.3),
        0.4 * fresh * (1.0 - dry),
    );
    let straw = season_colour(SEASON_STRAW, straw, 1.05).map(|c| c * (1.0 + (0.6 - 1.0) * root));
    mix(spring, straw, (0.9 + (0.7 - 0.9) * root) * dry)
}

/// `look`'s colour seen from afar (linear), at the time of year `season`
/// (`Season::uniform`: turned, bare, dry, fresh), as its blades are
/// coloured in grass.wgsl's `tuft_blade` on average: root to tip, the tips
/// browned by the layer's dryness, then the time of year's straw and green.
pub(super) fn far_color(look: &GrassLook, season: [f32; 4]) -> [f32; 3] {
    let [_, _, year, fresh] = season.map(|value| value.clamp(0.0, 1.0));
    let saturation = look.saturation;
    let kept = 1.0 - (1.0 - saturation) * 0.4;
    let linear = |c: [f32; 3], s: f32| {
        let [r, g, b, _] = toned(c, s, look.brightness, 0.0);
        [r, g, b]
    };
    let own = look.dryness.clamp(0.0, 1.0);
    let dryness = own + (1.0 - own) * year;
    let straw = linear(seasoned_straw(look.dry_color, year), kept);
    let root = linear(look.root_color, saturation);
    let [r, g, b] = linear(look.tip_color, saturation);
    let tip = [r * TIP_LIGHT[0], g * TIP_LIGHT[1], b * TIP_LIGHT[2]];
    let tip = mix(tip, straw, 0.45 * dryness);
    let year_dry = (year * SEASON_DRY_MEAN).clamp(0.0, 1.0);
    let root = seasoned(root, year_dry, fresh, 1.0, straw);
    let tip = seasoned(tip, year_dry, fresh, 0.0, straw);
    // A grass blade's foot is lifted toward its tip (`GRASS_ROOT_LIFT`).
    let root = mix(root, tip, ROOT_LIFT);
    let [r, g, b] = mix(root, tip, FAR_TIP);
    // Its own hue taken again (`FAR_DEEP_GREEN`), as the light deep in the
    // grass is (`GRASS_DEEP_GREEN` in grass.wgsl).
    let hue = |c: f32| 1.0 + FAR_DEEP_GREEN * ((c / g.max(1e-3)).min(1.0) - 1.0);
    [r * hue(r), g, b * hue(b)].map(|c| c * FAR_SHADE)
}

/// How `look` hides the ground from afar: x how fast its blades hide it
/// as more of it grows (its blades' area over a square unit where it grows
/// fully, times `FAR_COVER`), y the most it hides (a little less the more
/// it's gathered into clumps with bare ground between, `Clumping`). Where
/// `cover` of it grows it hides `y * (1 - exp(-x * cover))`: a thin
/// sprinkling of tall grass still hides most of the ground seen from afar
/// (Overgrown Street's painted lawn grows at about 0.3 and reads as grass;
/// hiding only 0.3 of the ground left it the soil's lighter green, PC
/// 2026-12-24), while a few sparse tufts on sand hide it only a little.
pub(super) fn far_hiding(look: &GrassLook) -> [f32; 2] {
    let area = 0.5
        * look.density.clamp(0.05, 64.0)
        * 6.0
        * look.blade_width.max(0.002)
        * look.blade_height.max(0.01);
    let fill = 1.0 - FAR_CLUMPS * look.clumping.clamp(0.0, 1.0);
    [FAR_COVER * area, fill.clamp(0.0, 1.0)]
}

/// How much of the ground `look` hides from afar where `cover` of it grows
/// (as `under_grass` works it out).
#[cfg(test)]
fn far_strength(look: &GrassLook, cover: f32) -> f32 {
    let [rate, most] = far_hiding(look);
    most * (1.0 - (-rate * cover).exp())
}

/// A layer as the ground reads it, at the time of year `season` and the
/// Grass Detail's `reach`.
pub(super) fn far_raw(look: &GrassLook, season: [f32; 4], reach: GrassReach) -> GrassFarRaw {
    let ends = (look.max_distance * reach.farthest).max(1.0);
    let full = full_distance(ends, reach.full);
    let color = far_color(look, season);
    let hiding = far_hiding(look);
    // From where the thicker levels have gone; and by where, past that, only the
    // sparse last level of tufts is left (they thin by a quarter each time
    // the distance doubles from `full`, three times), the ground must look
    // like the grass.
    let thin = TINT_FROM[0] * ends;
    let all = (4.0 * full).clamp(TINT_FROM[1] * ends, ends);
    GrassFarRaw {
        color: [color[0], color[1], color[2], hiding[0]],
        // z: how much its ground takes of the meadow's patches
        // (`meadow_tint` in lighting.wgsl), as its blades do.
        reach: [thin, all, look.color_variation.clamp(0.0, 1.0), hiding[1]],
    }
}

/// One terrain's grass ground on the GPU.
pub(super) struct GrassCover {
    /// Its layers' grounds' keys, hashed: made again when it changes.
    pub(super) key: u64,
    _texture: wgpu::Texture,
    pub(super) view: wgpu::TextureView,
    _bytes: Counted,
    /// World X and Z to texture coordinates ([`GrassUnder::place`]).
    place: [f32; 4],
    /// Which of the frame's grass fields are its layers, in channel order.
    fields: Vec<usize>,
}

/// Every terrain's grass ground, by its [`crate::TerrainLayers::id`].
pub(super) struct GrassCovers {
    covers: HashMap<u64, Cached<GrassCover>>,
    /// Each terrain's uniform part this frame.
    under: HashMap<u64, GrassUnder>,
    /// For terrains with no grass: nothing grows.
    pub(super) none: wgpu::TextureView,
    _none: wgpu::Texture,
    bytes: GpuBytes,
}

impl GrassCovers {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue, bytes: GpuBytes) -> Self {
        let (texture, view) = cover_texture(device, queue, 1, 1, &[0, 0, 0, 0]);
        Self {
            covers: HashMap::new(),
            under: HashMap::new(),
            none: view,
            _none: texture,
            bytes,
        }
    }

    /// Gets every terrain's grass ground in `fields` ready for this frame,
    /// at the time of year `season` and the Grass Detail's `reach`.
    pub(super) fn prepare(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        fields: &[GrassField],
        reach: GrassReach,
        season: [f32; 4],
        frame: u64,
    ) {
        self.under.clear();
        // Each terrain's layers, in the frame's order, that share the
        // first one's samples.
        let mut by_terrain: Vec<(u64, Vec<usize>)> = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            if field.terrain == 0 {
                continue;
            }
            match by_terrain.iter_mut().find(|(id, _)| *id == field.terrain) {
                Some((_, layers)) => {
                    let first = &fields[layers[0]].ground;
                    if layers.len() < GRASS_LAYERS && same_grid(first, &field.ground) {
                        layers.push(index);
                    }
                }
                None => by_terrain.push((field.terrain, vec![index])),
            }
        }
        for (terrain, layers) in by_terrain {
            let mut hasher = DefaultHasher::new();
            for &index in &layers {
                fields[index].ground.key.hash(&mut hasher);
                fields[index].look.lawn.to_bits().hash(&mut hasher);
            }
            let key = hasher.finish();
            let made = self
                .covers
                .get(&terrain)
                .and_then(|cached| cached.gpu.as_ref())
                .is_some_and(|cover| cover.key == key);
            if !made {
                let grounds: Vec<&GrassGround> =
                    layers.iter().map(|&i| fields[i].ground.as_ref()).collect();
                let lawns: Vec<f32> = layers.iter().map(|&i| fields[i].look.lawn).collect();
                let cover = make_cover(
                    device,
                    queue,
                    &self.bytes,
                    key,
                    (&grounds, &lawns),
                    layers.clone(),
                );
                self.covers.insert(
                    terrain,
                    Cached {
                        gpu: Some(cover),
                        last_drawn: frame,
                    },
                );
            }
            let Some(cached) = self.covers.get_mut(&terrain) else {
                continue;
            };
            cached.last_drawn = frame;
            let Some(cover) = cached.gpu.as_mut() else {
                continue;
            };
            cover.fields = layers;
            let mut under = GrassUnder {
                place: cover.place,
                ..GrassUnder::default()
            };
            for (slot, &index) in under.layers.iter_mut().zip(&cover.fields) {
                *slot = far_raw(&fields[index].look, season, reach);
            }
            if cover.fields.len() < GRASS_LAYERS {
                under.layers[GRASS_LAYERS - 1] = lawn_far(fields, &cover.fields, season);
            }
            self.under.insert(terrain, under);
        }
    }

    /// Terrain `terrain`'s grass this frame, if it has any.
    pub(super) fn of(&self, terrain: u64) -> Option<(&GrassCover, GrassUnder)> {
        let under = *self.under.get(&terrain)?;
        let cover = self.covers.get(&terrain)?.gpu.as_ref()?;
        Some((cover, under))
    }

    /// Frees the ground of terrains not drawn lately.
    pub(super) fn forget(&mut self, frame: u64, keep: u64) {
        self.covers
            .retain(|_, cached| frame - cached.last_drawn < keep);
    }
}

/// Whether `a` and `b` are the same grid of samples.
fn same_grid(a: &GrassGround, b: &GrassGround) -> bool {
    a.samples_x == b.samples_x
        && a.samples_z == b.samples_z
        && a.origin == b.origin
        && a.cell == b.cell
}

/// The texel values for `grounds` (sharing one grid), whose layers grow
/// as lawns by `lawns` (`GrassLook::lawn`, one a ground): each sample's
/// share that grows, a channel a ground (0 over holes and past the fourth),
/// and with fewer than four, the last channel how much of a lawn it is
/// ([`lawn_texels`]; the uniform says so, [`LAWN_CHANNEL`]).
pub(super) fn cover_texels(grounds: &[&GrassGround], lawns: &[f32]) -> Vec<u8> {
    let Some(first) = grounds.first() else {
        return Vec::new();
    };
    let count = (first.samples_x * first.samples_z) as usize;
    let mut texels = vec![0u8; count * 4];
    for (channel, ground) in grounds.iter().take(GRASS_LAYERS).enumerate() {
        for (texel, sample) in ground.samples.iter().take(count).enumerate() {
            // Below 0 is over a hole: none grows there.
            let grows = sample[1].clamp(0.0, 1.0);
            texels[texel * 4 + channel] = (grows * 255.0).round() as u8;
        }
    }
    if grounds.len() < GRASS_LAYERS
        && let Some(lawn) = lawn_texels(grounds, lawns)
    {
        for (texel, lawn) in lawn.into_iter().enumerate() {
            texels[texel * 4 + 3] = lawn;
        }
    }
    texels
}

/// The fourth layer's `color[3]` when the cover's last channel is the lawn
/// ([`cover_texels`]). Must match `GRASS_LAWN_CHANNEL` in terrain.wgsl.
const LAWN_CHANNEL: f32 = -1.0;

/// The fourth layer's slot when the cover's last channel is the lawn: the
/// lawn's colour from afar (that of `layers`' first that grows as a lawn
/// or, failing that, that's mown, a terrain's layers sharing its mowing)
/// and [`LAWN_CHANNEL`], then its mowing stripes (x: 1 with them, y: which
/// way, radians).
fn lawn_far(fields: &[GrassField], layers: &[usize], season: [f32; 4]) -> GrassFarRaw {
    let count = layers.first().map_or(0, |&first| {
        let ground = &fields[first].ground;
        (ground.samples_x * ground.samples_z) as usize
    });
    let Some(&index) = layers
        .iter()
        .find(|&&index| fields[index].look.lawn > 0.0)
        .or_else(|| {
            layers
                .iter()
                .find(|&&index| fields[index].ground.mown.len() == count)
        })
        .or(layers.first())
    else {
        return GrassFarRaw {
            color: [0.0, 0.0, 0.0, LAWN_CHANNEL],
            ..GrassFarRaw::default()
        };
    };
    let look = &fields[index].look;
    // A layer grown as a lawn keeps its own colours; grass mown to one
    // takes the lawn's (as grass.wgsl's `tuft_blade`).
    let colours = if look.lawn > 0.0 {
        *look
    } else {
        as_lawn(look)
    };
    let [r, g, b] = far_color(&colours, season).map(|c| c * LAWN_SHADE / FAR_SHADE);
    GrassFarRaw {
        color: [r, g, b, LAWN_CHANNEL],
        reach: [
            f32::from(u8::from(look.mowing_stripes)),
            look.stripe_angle.to_radians(),
            0.0,
            0.0,
        ],
    }
}

/// How dark a lawn's ground is against its blades' colour (as
/// [`FAR_SHADE`] is for a field's): its blades are short and lit nearly as
/// the ground is (`GRASS_LAWN_UP` in grass.wgsl), so there's little shade
/// down between them; at the field's 0.6 every tuft stood out lighter
/// than the ground under it.
const LAWN_SHADE: f32 = 0.88;

/// Grass mown at least this far starts to grow as a lawn, and this far is
/// all lawn. Must match `GRASS_LAWN_FROM` and `GRASS_LAWN_FULL` in
/// grass_field.wgsl.
const LAWN_FROM: f32 = 0.7;
const LAWN_FULL: f32 = 0.82;

/// How much of a lawn grass mown `mown` (0 to 1) is, as `grass_lawn` in
/// grass_field.wgsl.
fn lawn_share(mown: f32) -> f32 {
    let t = ((mown - LAWN_FROM) / (LAWN_FULL - LAWN_FROM)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much of a lawn each sample of `grounds` (sharing one grid) is:
/// mown to one, from the first that's mown anywhere (a terrain's layers
/// share its mowing), or as much of a layer that grows as one (`lawns`,
/// its `GrassLook::lawn`) as grows there; `None` when none is. Grass is
/// drawn only round the camera and a lawn's blades are short and fine, so
/// under a lawn the ground takes the grass's colour near the camera too
/// (`under_grass` in terrain.wgsl).
pub(super) fn lawn_texels(grounds: &[&GrassGround], lawns: &[f32]) -> Option<Vec<u8>> {
    let first = grounds.first()?;
    let count = (first.samples_x * first.samples_z) as usize;
    let mut texels = vec![0u8; count];
    if let Some(mown) = grounds.iter().find(|ground| ground.mown.len() == count) {
        for (texel, &cut) in texels.iter_mut().zip(&mown.mown) {
            *texel = (lawn_share(f32::from(cut) / 255.0) * 255.0).round() as u8;
        }
    }
    for (ground, &lawn) in grounds.iter().zip(lawns) {
        let lawn = lawn.clamp(0.0, 1.0);
        if lawn <= 0.0 {
            continue;
        }
        for (texel, sample) in texels.iter_mut().zip(ground.samples.iter().take(count)) {
            let grows = sample[1].clamp(0.0, 1.0);
            *texel = (*texel).max((grows * lawn * 255.0).round() as u8);
        }
    }
    texels.iter().any(|&lawn| lawn > 0).then_some(texels)
}

fn make_cover(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bytes: &GpuBytes,
    key: u64,
    (grounds, lawns): (&[&GrassGround], &[f32]),
    fields: Vec<usize>,
) -> GrassCover {
    let first = grounds[0];
    let (width, height) = (first.samples_x.max(1), first.samples_z.max(1));
    let texels = cover_texels(grounds, lawns);
    let (texture, view) = cover_texture(device, queue, width, height, &texels);
    let levels: u64 = mip_levels(width, height, &texels)
        .iter()
        .map(|(w, h, _)| u64::from(*w) * u64::from(*h) * 4)
        .sum();
    // Texel (i, j) is sample (i, j): its middle at the sample.
    let span = [
        first.cell[0].max(1e-4) * width as f32,
        first.cell[1].max(1e-4) * height as f32,
    ];
    let scale = [1.0 / span[0], 1.0 / span[1]];
    let place = [
        scale[0],
        scale[1],
        (0.5 * first.cell[0] - first.origin[0]) * scale[0],
        (0.5 * first.cell[1] - first.origin[1]) * scale[1],
    ];
    GrassCover {
        key,
        _texture: texture,
        view,
        _bytes: bytes.count(levels),
        place,
        fields,
    }
}

/// An Rgba8 texture of `width` × `height` `texels` with its mipmaps.
fn cover_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    texels: &[u8],
) -> (wgpu::Texture, wgpu::TextureView) {
    let levels = mip_levels(width, height, texels);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("grass under terrain"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (w, h, pixels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(*h),
            },
            wgpu::Extent3d {
                width: *w,
                height: *h,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layers_colour_from_afar_is_its_blades_shaded_and_dries_with_the_year() {
        let look = GrassLook::default();
        let summer = far_color(&look, [0.0; 4]);
        let autumn = far_color(&look, [0.0, 0.0, 1.0, 0.0]);
        // Green in summer, darker than its tips.
        assert!(summer[1] > summer[0] && summer[1] > summer[2], "{summer:?}");
        // Browner as the year dries: red catches up with green.
        assert!(
            autumn[0] / autumn[1] > summer[0] / summer[1] + 0.2,
            "{summer:?} {autumn:?}"
        );
    }

    #[test]
    fn a_lawn_is_its_own_brighter_greyer_green_and_still_dries_with_the_year() {
        let look = GrassLook::default();
        let field = far_color(&look, [0.0; 4]);
        let lawn = far_color(&as_lawn(&look), [0.0; 4]);
        let autumn = far_color(&as_lawn(&look), [0.0, 0.0, 1.0, 0.0]);
        // Brighter than the meadow, still green, and less saturated (a
        // park lawn's mid green, a little olive and grey, not neon).
        let saturation = |c: [f32; 3]| (c[1] - c[2].min(c[0])) / c[1];
        assert!(lawn[1] > field[1] * 1.15, "{lawn:?} {field:?}");
        assert!(lawn[1] > lawn[0] && lawn[1] > lawn[2], "{lawn:?}");
        assert!(saturation(lawn) < saturation(field), "{lawn:?} {field:?}");
        assert!(
            autumn[0] / autumn[1] > lawn[0] / lawn[1] + 0.2,
            "{lawn:?} {autumn:?}"
        );
        // The layer's own Brightness still changes it.
        let dim = far_color(
            &as_lawn(&GrassLook {
                brightness: 0.5,
                ..look
            }),
            [0.0; 4],
        );
        assert!((dim[1] - 0.5 * lawn[1]).abs() < 1e-4, "{dim:?} {lawn:?}");
    }

    #[test]
    fn thin_or_clumped_grass_hides_less_of_the_ground() {
        let full = far_strength(&GrassLook::default(), 1.0);
        let thin = far_strength(
            &GrassLook {
                density: 0.5,
                ..GrassLook::default()
            },
            1.0,
        );
        let clumped = far_strength(
            &GrassLook {
                clumping: 1.0,
                ..GrassLook::default()
            },
            1.0,
        );
        assert!(full > 0.75 && full <= 1.0, "{full}");
        assert!(thin < 0.75 * full, "{thin} vs {full}");
        assert!(clumped < full, "{clumped} vs {full}");
        // Overgrown Street's lawn (tall, density 10) painted at 0.3 hides
        // nearly as much as where it grows fully.
        let lawn = GrassLook {
            density: 10.0,
            blade_height: 1.77,
            clumping: 0.5,
            ..GrassLook::default()
        };
        let sprinkled = far_strength(&lawn, 0.3);
        assert!(sprinkled > 0.8 * far_strength(&lawn, 1.0), "{sprinkled}");
        assert_eq!(far_strength(&lawn, 0.0), 0.0);
    }

    #[test]
    fn the_ground_takes_on_the_grass_from_where_it_thins_out_to_where_it_ends() {
        let look = GrassLook {
            max_distance: 200.0,
            ..GrassLook::default()
        };
        let high = far_raw(&look, [0.0; 4], crate::graphics::GrassDetail::High.reach());
        let low = far_raw(&look, [0.0; 4], crate::graphics::GrassDetail::Low.reach());
        // High's ground starts taking the grass's colour at 130 units (0.65
        // of 200), its third level of tufts ends by 152 (4 × its first
        // reach, 38), and the ground has all of the colour by 170.
        assert!((high.reach[0] - 130.0).abs() < 1e-3, "{:?}", high.reach);
        assert!((high.reach[1] - 170.0).abs() < 1e-3, "{:?}", high.reach);
        // Low draws to 0.6 of it, and its levels are shorter.
        assert!(
            low.reach[1] <= 120.0 && low.reach[1] > low.reach[0],
            "{:?}",
            low.reach
        );
        assert!(low.reach[0] < high.reach[0]);
    }

    #[test]
    fn each_layer_is_a_channel_and_holes_grow_nothing() {
        let ground = |key, values: Vec<[f32; 2]>| GrassGround {
            key,
            samples_x: 2,
            samples_z: 1,
            origin: [0.0, 0.0],
            cell: [1.0, 1.0],
            height_range: [0.0, 0.0],
            samples: values,
            mown: Vec::new(),
            edge: Vec::new(),
            edge_split: 1,
        };
        let a = ground(1, vec![[0.0, 1.0], [0.0, -1.5]]);
        let b = ground(2, vec![[0.0, 0.5], [0.0, 0.0]]);
        assert_eq!(
            cover_texels(&[&a, &b], &[0.0; 2]),
            vec![255, 128, 0, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn only_grass_mown_to_a_lawn_turns_the_ground_under_it_green_near_by() {
        let ground = |key, mown: Vec<u8>| GrassGround {
            key,
            samples_x: 3,
            samples_z: 1,
            origin: [0.0, 0.0],
            cell: [1.0, 1.0],
            height_range: [0.0, 0.0],
            samples: vec![[0.0, 1.0]; 3],
            mown,
            edge: Vec::new(),
            edge_split: 1,
        };
        let unmown = ground(1, Vec::new());
        // A farm track's middle strip (0.6) is shorter grass, not a lawn.
        let track = ground(2, vec![0, 153, 0]);
        assert_eq!(lawn_texels(&[&unmown], &[0.0]), None);
        assert_eq!(lawn_texels(&[&track], &[0.0]), None);
        let lawn = ground(3, vec![0, 191, 230]);
        let texels = lawn_texels(&[&unmown, &lawn], &[0.0; 2]).unwrap();
        assert_eq!(texels[0], 0);
        assert!(texels[1] > 0 && texels[1] < 255, "{texels:?}");
        assert_eq!(texels[2], 255);
    }

    #[test]
    fn a_layer_grown_as_a_lawn_turns_the_ground_under_it_green_as_far_as_it_grows() {
        let ground = GrassGround {
            key: 1,
            samples_x: 3,
            samples_z: 1,
            origin: [0.0, 0.0],
            cell: [1.0, 1.0],
            height_range: [0.0, 0.0],
            samples: vec![[0.0, 0.0], [0.0, 0.5], [0.0, 1.0]],
            mown: Vec::new(),
            edge: Vec::new(),
            edge_split: 1,
        };
        // Unmown, grown as a field: no lawn.
        assert_eq!(lawn_texels(&[&ground], &[0.0]), None);
        // Grown as a lawn: as much as grows, none where none does.
        assert_eq!(lawn_texels(&[&ground], &[1.0]), Some(vec![0, 128, 255]));
        assert_eq!(cover_texels(&[&ground], &[1.0])[8 + 3], 255);
    }

    #[test]
    fn the_lawn_starts_and_is_full_where_the_grass_shader_says() {
        let shader = include_str!("../grass_field.wgsl");
        let constant = |name: &str| -> f32 {
            let line = shader
                .lines()
                .find(|line| line.starts_with(&format!("const {name}: f32 = ")))
                .unwrap_or_else(|| panic!("{name} in grass_field.wgsl"));
            line.split('=')
                .nth(1)
                .unwrap()
                .trim()
                .trim_end_matches(';')
                .parse()
                .unwrap()
        };
        assert_eq!(constant("GRASS_LAWN_FROM"), LAWN_FROM);
        assert_eq!(constant("GRASS_LAWN_FULL"), LAWN_FULL);
        let terrain = include_str!("../terrain.wgsl");
        assert!(terrain.contains(&format!(
            "const GRASS_LAWN_CHANNEL: f32 = {LAWN_CHANNEL:?};"
        )));
        let stripes = |shader: &str| {
            shader
                .lines()
                .find(|line| line.starts_with("const GRASS_STRIPE_WIDTH: f32 = "))
                .map(str::to_owned)
        };
        assert!(stripes(terrain).is_some());
        assert_eq!(stripes(terrain), stripes(shader));
        // Far off, a lawn's blades take the colour `lawn_far` gives its
        // ground.
        let blades = include_str!("../grass.wgsl");
        for (name, value) in [
            ("GRASS_LAWN_FAR_TIP", FAR_TIP),
            ("GRASS_LAWN_GROUND_SHADE", LAWN_SHADE),
            // And a field's far tufts the colour `far_color` gives its.
            ("GRASS_FIELD_FAR_SHADE", FAR_SHADE),
            ("GRASS_FIELD_DEEP_GREEN", FAR_DEEP_GREEN),
        ] {
            assert!(
                blades.contains(&format!("const {name}: f32 = {value:?};")),
                "{name} in grass.wgsl"
            );
        }
        // A field's colour from afar is its blades' own: feet lifted
        // toward their tips, the tips lighter.
        assert!(blades.contains(&format!("const GRASS_ROOT_LIFT: f32 = {ROOT_LIFT:?};")));
        let [r, g, b] = TIP_LIGHT;
        assert!(blades.contains(&format!(
            "const GRASS_TIP_LIGHT: vec3<f32> = vec3<f32>({r:?}, {g:?}, {b:?});"
        )));
        // The lawn rides in the last channel only while it's free.
        let ground = |key| GrassGround {
            key,
            samples_x: 1,
            samples_z: 1,
            origin: [0.0, 0.0],
            cell: [1.0, 1.0],
            height_range: [0.0, 0.0],
            samples: vec![[0.0, 1.0]],
            mown: vec![255],
            edge: Vec::new(),
            edge_split: 1,
        };
        let (a, b, c, d) = (ground(1), ground(2), ground(3), ground(4));
        assert_eq!(cover_texels(&[&a], &[0.0]), vec![255, 0, 0, 255]);
        assert_eq!(cover_texels(&[&a, &b, &c, &d], &[0.0; 4]), vec![255; 4]);
        let unmown = GrassGround {
            mown: Vec::new(),
            ..ground(5)
        };
        assert_eq!(cover_texels(&[&unmown], &[0.0]), vec![255, 0, 0, 0]);
    }
}
