//! The looks of the built-in materials: Wood's grain, Wood Planks' boards,
//! Marble's veins, Brick's courses, and so on. Each is a grey pattern, a
//! normal map and a map of roughness (red) and ambient occlusion (green),
//! tiling, made the first time a part of that material is drawn.
//!
//! The pattern is grey, so a material never changes a part's colour: the
//! part's `Color` is the colour it shows, and the pattern only lightens
//! and darkens it about an average of `Material::pattern_average` (0.62 in
//! linear light, about 0.81 in sRGB; Metal, Ice and Rubber lighter). Its `Roughness` likewise scales the roughness map,
//! which only varies it. (Before project format 7 the maps were coloured
//! and multiplied the part's colour: `axcenity_project`'s upgrade gives
//! older parts the colour they showed.)
//!
//! Wood, Wood Planks, Marble, Concrete, Brick, Fabric and Sand are
//! photographed (Poly Haven's CC0 sets, `assets/surfaces/README.md`),
//! embedded in the engine as JPEGs (in a web page fetched after the engine
//! starts, `axcenity_platform::streamed`: a part of one draws plain until
//! its maps arrive); Granite, Slate, Metal, Ice and Rubber
//! are worked out here, so neither the engine nor a project carries
//! image files for them.
//!
//! Each also says how its repeats are hidden ([`Variety`]): a pattern
//! without joints reads each stretch of the surface from another place of
//! its maps; one whose joints must stay lined up (planks, bricks, slabs,
//! weave) gets only lighter and darker patches.

use std::sync::{Arc, OnceLock};

use axcenity_core::Material as Kind;
use axcenity_platform::streamed::Embedded;
use axcenity_render::{Channel, ChannelMap, Material, NormalMap, TextureSource, Variety};

/// How many pixels wide and tall each worked-out map is.
const SIZE: usize = 512;
/// Granite's crystals are a few millimetres, so it's worked out finer.
const FINE_SIZE: usize = 1024;
/// Texture keys of the built-in surfaces. Project images count up from 1,
/// so they never reach these. Each material reserves 4 consecutive keys
/// (color, normal, roughness and occlusion, one spare).
const KEY_BASE: u64 = 0xB017_0000_0000_0000;

/// One built-in material's PBR maps.
pub(crate) struct Surface {
    color: Arc<dyn TextureSource>,
    normal: Arc<dyn TextureSource>,
    /// Roughness in red, ambient occlusion in green.
    rough_ao: Arc<dyn TextureSource>,
    normal_strength: f32,
    variety: Variety,
}

impl Surface {
    /// Puts these maps onto `material`.
    pub(crate) fn apply(&self, material: &mut Material) {
        material.base_color_texture = Some(self.color.clone());
        material.maps.normal = Some(NormalMap {
            texture: self.normal.clone(),
            scale: self.normal_strength,
            flip_green: false,
        });
        material.maps.roughness = Some(ChannelMap {
            texture: self.rough_ao.clone(),
            channel: Channel::Red,
            invert: false,
        });
        material.maps.occlusion = Some(ChannelMap {
            texture: self.rough_ao.clone(),
            channel: Channel::Green,
            invert: false,
        });
        material.maps.occlusion_strength = 0.75;
        material.variety = self.variety;
    }
}

/// The RGBA pixel buffers of a built-in material (`Wood`, `Brick`,
/// `Concrete`, …), used when baking a Part's built-in material into a grouped
/// `.glb` mesh.
pub struct BuiltInMaps {
    pub width: u32,
    pub height: u32,
    pub color: Vec<u8>,
    pub normal: Vec<u8>,
    /// glTF metallic-roughness packing: blue = 255 (scaled by `metallicFactor`),
    /// green = roughness (scaled by `roughnessFactor`).
    pub metal_rough: Vec<u8>,
    pub occlusion: Vec<u8>,
}

/// Returns the RGBA textures for a built-in material (`Wood`, `Brick`,
/// `Concrete`, `Metal`, …), or `None` for flat materials (`Plastic`,
/// `SmoothPlastic`, `Glass`, `Neon`).
pub fn built_in_maps(kind: Kind) -> Option<BuiltInMaps> {
    let surface = of(kind)?;
    let (width, height) = surface.color.size();
    let packed = surface.rough_ao.rgba();
    let mut metal_rough = Vec::with_capacity(packed.len());
    let mut occlusion = Vec::with_capacity(packed.len());
    for px in packed.chunks_exact(4) {
        // Red unused (255), Green = roughness, Blue = 255 so metallicFactor applies cleanly.
        metal_rough.extend_from_slice(&[255, px[0], 255, 255]);
        occlusion.extend_from_slice(&[px[1], px[1], px[1], 255]);
    }
    Some(BuiltInMaps {
        width,
        height,
        color: surface.color.rgba().to_vec(),
        normal: surface.normal.rgba().to_vec(),
        metal_rough,
        occlusion,
    })
}

/// `kind`'s maps, or `None` for a material drawn flat (`Plastic`,
/// `SmoothPlastic`, `Glass`, `Neon`). Made once, on first use.
pub(crate) fn of(kind: Kind) -> Option<&'static Surface> {
    static MADE: [OnceLock<Option<Surface>>; Kind::ALL.len()] =
        [const { OnceLock::new() }; Kind::ALL.len()];
    let index = Kind::ALL.iter().position(|&item| item == kind)?;
    let made = &MADE[index];
    // In a web page a photographed material's maps may not be here yet:
    // drawn plain this frame, made once they are.
    if made.get().is_none() && photo_of(kind).is_some_and(|photo| !photo.arrived()) {
        return None;
    }
    made.get_or_init(|| make(kind, index)).as_ref()
}

/// The photographed materials' maps a web page fetches after the engine
/// starts, by their path under `assets/` (a web build's `engine/`).
pub fn streamed_files() -> impl Iterator<Item = &'static str> {
    Kind::ALL
        .into_iter()
        .filter_map(photo_of)
        .flat_map(|photo| [photo.color, photo.normal, photo.rough_ao])
        .map(|file| file.path())
}

/// A map held in memory.
struct Map {
    key: u64,
    size: usize,
    rgba: Vec<u8>,
}

impl TextureSource for Map {
    fn key(&self) -> u64 {
        self.key
    }
    fn size(&self) -> (u32, u32) {
        (self.size as u32, self.size as u32)
    }
    fn rgba(&self) -> &[u8] {
        &self.rgba
    }
}

/// A photographed material's three maps, as `assets/surfaces/bake.py`
/// writes them.
struct Photo {
    color: Embedded,
    normal: Embedded,
    rough_ao: Embedded,
}

impl Photo {
    /// Whether all three maps are here (always, but in a web page).
    fn arrived(&self) -> bool {
        [self.color, self.normal, self.rough_ao]
            .iter()
            .all(|file| file.bytes().is_some())
    }
}

macro_rules! photo {
    ($name:literal) => {
        Photo {
            color: axcenity_platform::embedded!(concat!("surfaces/", $name, "_color.jpg")),
            normal: axcenity_platform::embedded!(concat!("surfaces/", $name, "_normal.jpg")),
            rough_ao: axcenity_platform::embedded!(concat!("surfaces/", $name, "_rough_ao.jpg")),
        }
    };
}

/// `kind`'s photographs, for the photographed materials.
fn photo_of(kind: Kind) -> Option<Photo> {
    Some(match kind {
        Kind::Wood => photo!("wood"),
        Kind::WoodPlanks => photo!("wood_planks"),
        Kind::Marble => photo!("marble"),
        Kind::Concrete => photo!("concrete"),
        Kind::Brick => photo!("brick"),
        Kind::Fabric => photo!("fabric"),
        Kind::Sand => photo!("sand"),
        _ => return None,
    })
}

/// How each built-in material is made.
enum Look {
    Photo(Photo),
    /// Worked out at this size.
    Worked(Box<dyn Fn(f32, f32) -> Texel>, usize),
}

/// How `kind` looks, its normal map's strength and how its repeats are
/// hidden, or `None` for a flat one.
fn look_of(kind: Kind) -> Option<(Look, f32, Variety)> {
    // A pattern with nothing to keep lined up reads each stretch from
    // another place of its maps; one with joints only gets patches.
    let shuffled = Variety {
        shuffle: 1.0,
        patches: 0.5,
    };
    let lined_up = Variety {
        shuffle: 0.0,
        patches: 0.5,
    };
    let worked = |shade: Box<dyn Fn(f32, f32) -> Texel>| Look::Worked(shade, SIZE);
    let photo = || Look::Photo(photo_of(kind).expect("a photographed material"));
    Some(match kind {
        Kind::Wood | Kind::Concrete | Kind::Sand => (photo(), 1.0, shuffled),
        Kind::Marble => (photo(), 0.8, shuffled),
        Kind::WoodPlanks | Kind::Brick | Kind::Fabric => (photo(), 1.0, lined_up),
        Kind::Granite => (Look::Worked(Box::new(granite()), FINE_SIZE), 1.0, shuffled),
        Kind::Slate => (worked(Box::new(slate())), 1.0, lined_up),
        Kind::Metal => (worked(Box::new(metal())), 1.0, shuffled),
        Kind::Ice => (worked(Box::new(ice())), 1.0, shuffled),
        Kind::Rubber => (worked(Box::new(rubber())), 1.0, shuffled),
        Kind::Plastic | Kind::SmoothPlastic | Kind::Glass | Kind::Neon => return None,
    })
}

/// What a material is at one point of its tile.
#[derive(Clone, Copy)]
struct Texel {
    /// How far the surface stands out, in pixels of the map (drives normal map).
    height: f32,
    /// sRGB albedo, 0 to 1. Only its brightness is kept, as a grey about
    /// the pattern's average.
    color: [f32; 3],
    /// Multiplies the part's `Roughness`, 0 to 1.
    roughness: f32,
    /// Ambient occlusion, 0 (deep crevice) to 1 (fully open).
    occlusion: f32,
}

fn make(kind: Kind, index: usize) -> Option<Surface> {
    let (look, normal_strength, variety) = look_of(kind)?;
    let (size, color, normal, rough_ao) = match look {
        Look::Photo(photo) => photographed(&photo),
        Look::Worked(shade, size) => worked_out(&*shade, size, kind.pattern_average()?),
    };
    let map = |slot: u64, rgba: Vec<u8>| -> Arc<dyn TextureSource> {
        Arc::new(Map {
            key: KEY_BASE + index as u64 * 4 + slot,
            size,
            rgba,
        })
    };
    Some(Surface {
        color: map(0, color),
        normal: map(1, normal),
        rough_ao: map(2, rough_ao),
        normal_strength,
        variety,
    })
}

/// A photographed material's maps as RGBA: its size, grey, normal map and
/// roughness and occlusion.
fn photographed(photo: &Photo) -> (usize, Vec<u8>, Vec<u8>, Vec<u8>) {
    let decode = |file: Embedded| {
        let bytes = file.bytes().expect("made only once the maps are here");
        image::load_from_memory_with_format(bytes, image::ImageFormat::Jpeg)
            .expect("the built-in surface maps are JPEGs")
            .to_rgba8()
    };
    let color = decode(photo.color);
    let size = color.width() as usize;
    (
        size,
        color.into_raw(),
        decode(photo.normal).into_raw(),
        decode(photo.rough_ao).into_raw(),
    )
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// A worked-out material's maps as RGBA, `size` wide: its grey is the
/// texels' brightness, scaled to average `average_wanted` (linear).
fn worked_out(
    shade: &dyn Fn(f32, f32) -> Texel,
    size: usize,
    average_wanted: f32,
) -> (usize, Vec<u8>, Vec<u8>, Vec<u8>) {
    let texels: Vec<Texel> = (0..size * size)
        .map(|i| {
            let (x, y) = (i % size, i / size);
            shade(x as f32 / size as f32, y as f32 / size as f32)
        })
        .collect();
    let luminance: Vec<f32> = texels
        .iter()
        .map(|texel| {
            let [r, g, b] = texel.color.map(srgb_to_linear);
            0.2126 * r + 0.7152 * g + 0.0722 * b
        })
        .collect();
    // Scaled to the average wanted; the brightest texels stop at white, so
    // the scale is refined a few times to make up for what they lose.
    let mut scale = 1.0;
    for _ in 0..6 {
        let average = luminance
            .iter()
            .map(|&value| (value * scale).min(1.0))
            .sum::<f32>()
            / luminance.len() as f32;
        scale *= average_wanted / average.max(1e-4);
    }
    let mut color = Vec::with_capacity(texels.len() * 4);
    let mut normal = Vec::with_capacity(texels.len() * 4);
    let mut rough_ao = Vec::with_capacity(texels.len() * 4);
    let height = |x: usize, y: usize| texels[(y % size) * size + (x % size)].height;
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    // Heights are in pixels of a 512 map: a finer map's steps are smaller.
    let slope_scale = 0.25 * size as f32 / SIZE as f32;
    for (i, texel) in texels.iter().enumerate() {
        let (x, y) = (i % size, i / size);
        let xm = x + size - 1;
        let xp = x + 1;
        let ym = y + size - 1;
        let yp = y + 1;

        let grey = byte(linear_to_srgb(luminance[i] * scale));
        color.extend([grey, grey, grey, 255]);

        // Tileable 3×3 Sobel gradient produces smoother, cleaner normals than a
        // 2-tap difference. Sloping up to the right tips left; V runs down the
        // image, so sloping up downward tips up (OpenGL green-up normal map).
        let dx = (height(xp, ym) + 2.0 * height(xp, y) + height(xp, yp))
            - (height(xm, ym) + 2.0 * height(xm, y) + height(xm, yp));
        let dy = (height(xm, yp) + 2.0 * height(x, yp) + height(xp, yp))
            - (height(xm, ym) + 2.0 * height(x, ym) + height(xp, ym));
        let (nx, ny, nz) = (-dx * slope_scale, dy * slope_scale, 1.0);
        let length = (nx * nx + ny * ny + nz * nz).sqrt();
        normal.extend([nx / length, ny / length, nz / length].map(|n: f32| byte(n * 0.5 + 0.5)));
        normal.push(255);

        rough_ao.extend([byte(texel.roughness), byte(texel.occlusion), 0, 255]);
    }
    (size, color, normal, rough_ao)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// C2-continuous quintic interpolation avoids grid-aligned creases in normals.
fn quintic(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn xorshift(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    (*state >> 8) as f32 / 16_777_216.0
}

/// Value noise on a grid that wraps around, so what's made from it tiles.
struct Noise {
    columns: usize,
    rows: usize,
    values: Vec<f32>,
}

impl Noise {
    fn new(seed: u32, columns: usize, rows: usize) -> Noise {
        let mut state = seed.wrapping_mul(2_654_435_761) | 1;
        let values = (0..columns * rows).map(|_| xorshift(&mut state)).collect();
        Noise {
            columns,
            rows,
            values,
        }
    }

    /// From 0 to 1, at `u`, `v` (each wrapping at 1).
    fn at(&self, u: f32, v: f32) -> f32 {
        let (x, y) = (
            u.rem_euclid(1.0) * self.columns as f32,
            v.rem_euclid(1.0) * self.rows as f32,
        );
        let (cell_x, cell_y) = (x.floor(), y.floor());
        let (tx, ty) = (quintic(x - cell_x), quintic(y - cell_y));
        let value = |dx: usize, dy: usize| {
            let column = (cell_x as usize + dx) % self.columns;
            let row = (cell_y as usize + dy) % self.rows;
            self.values[row * self.columns + column]
        };
        let top = value(0, 0) + (value(1, 0) - value(0, 0)) * tx;
        let bottom = value(0, 1) + (value(1, 1) - value(0, 1)) * tx;
        top + (bottom - top) * ty
    }
}

/// Several [`Noise`] layers (FBM), each twice as fine and half as strong as
/// the one before. From 0 to 1.
struct Layers(Vec<Noise>);

impl Layers {
    fn new(seed: u32, columns: usize, rows: usize, count: u32) -> Layers {
        Layers(
            (0..count)
                .map(|i| Noise::new(seed + i * 29, columns << i, rows << i))
                .collect(),
        )
    }

    fn at(&self, u: f32, v: f32) -> f32 {
        let (mut sum, mut total, mut strength) = (0.0, 0.0, 1.0);
        for layer in &self.0 {
            sum += layer.at(u, v) * strength;
            total += strength;
            strength *= 0.5;
        }
        sum / total
    }

    /// Ridged multi-fractal noise (sharp creases / cracks / veins), 0 to 1.
    fn ridged(&self, u: f32, v: f32) -> f32 {
        let (mut sum, mut total, mut strength) = (0.0, 0.0, 1.0);
        for layer in &self.0 {
            let ridge = 1.0 - (layer.at(u, v) * 2.0 - 1.0).abs();
            sum += ridge * ridge * strength;
            total += strength;
            strength *= 0.5;
        }
        sum / total
    }
}

/// Tileable Voronoi / Worley cellular noise on a `columns × rows` grid.
struct Cellular {
    columns: usize,
    rows: usize,
    /// Per-cell `(jx, jy, id)` with jitter in `[0.1, 0.9]` and `id` in `[0, 1)`.
    cells: Vec<(f32, f32, f32)>,
}

#[derive(Clone, Copy)]
struct CellHit {
    /// Distance to the nearest feature point (in cell units).
    f1: f32,
    /// Distance to the nearest cell border (`f2 - f1`).
    edge: f32,
    /// Stable pseudo-random value in `[0, 1)` for the owning cell.
    id: f32,
}

impl Cellular {
    fn new(seed: u32, columns: usize, rows: usize) -> Cellular {
        let mut state = seed.wrapping_mul(1_597_334_677) | 1;
        let cells = (0..columns * rows)
            .map(|_| {
                let jx = 0.08 + xorshift(&mut state) * 0.84;
                let jy = 0.08 + xorshift(&mut state) * 0.84;
                let id = xorshift(&mut state);
                (jx, jy, id)
            })
            .collect();
        Cellular {
            columns,
            rows,
            cells,
        }
    }

    fn at(&self, u: f32, v: f32) -> CellHit {
        let x = u.rem_euclid(1.0) * self.columns as f32;
        let y = v.rem_euclid(1.0) * self.rows as f32;
        let cx = x.floor() as isize;
        let cy = y.floor() as isize;
        let cols = self.columns as isize;
        let rows = self.rows as isize;

        let mut d1 = f32::MAX;
        let mut d2 = f32::MAX;
        let mut best_id = 0.0;

        for oy in -1..=1 {
            let ny = (cy + oy).rem_euclid(rows) as usize;
            let base_y = (cy + oy) as f32;
            for ox in -1..=1 {
                let nx = (cx + ox).rem_euclid(cols) as usize;
                let (jx, jy, id) = self.cells[ny * self.columns + nx];
                let dx = (cx + ox) as f32 + jx - x;
                let dy = base_y + jy - y;
                let d = (dx * dx + dy * dy).sqrt();
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    best_id = id;
                } else if d < d2 {
                    d2 = d;
                }
            }
        }

        CellHit {
            f1: d1,
            edge: (d2 - d1).max(0.0),
            id: best_id,
        }
    }
}

fn granite() -> impl Fn(f32, f32) -> Texel {
    // Crystals a few millimetres across (a map is a part's 8-unit tile,
    // about 2.2 m): until 2026-12-23 they were 5 cm and the stone read as
    // camouflage blotches.
    let coarse = Cellular::new(79, 150, 150);
    let fine = Cellular::new(83, 360, 360);
    let macro_var = Layers::new(89, 6, 6, 3);
    let sparkle = Noise::new(97, 512, 512);
    move |u, v| {
        let c1 = coarse.at(u, v);
        let c2 = fine.at(u, v);
        let blotch = macro_var.at(u, v);

        // Interlocking mineral crystals: biotite (dark), feldspar (mid),
        // quartz (pale), each grain its own shade.
        let crystal = if c1.id < 0.2 {
            lerp(0.12, 0.22, c2.id)
        } else if c1.id < 0.64 {
            lerp(0.5, 0.66, c2.id)
        } else {
            lerp(0.72, 0.86, c2.id)
        };
        // Fine flecks break up the larger grains.
        let fleck = if c2.id < 0.14 {
            0.16
        } else if c2.id > 0.9 {
            0.9
        } else {
            crystal
        };
        let mut tone = lerp(crystal, fleck, 0.4) * lerp(0.94, 1.05, blotch);
        // Glinting mica catches the light.
        let glint = smooth(0.86, 0.96, sparkle.at(u, v));
        tone = lerp(tone, 0.95, glint * 0.35);

        let edge_ao = smooth(0.0, 0.12, c1.edge);
        // Cut and polished: the grains barely stand out.
        let facet_h = (1.0 - c1.f1).clamp(0.0, 1.0) * 0.25 + (1.0 - c2.f1).clamp(0.0, 1.0) * 0.12;
        Texel {
            height: facet_h * edge_ao,
            color: [tone; 3],
            roughness: (0.8 - glint * 0.45 + (1.0 - edge_ao) * 0.1).clamp(0.2, 1.0),
            occlusion: (0.9 + edge_ao * 0.1).clamp(0.85, 1.0),
        }
    }
}

fn slate() -> impl Fn(f32, f32) -> Texel {
    let warp = Layers::new(131, 4, 4, 4);
    let flakes = Cellular::new(137, 10, 18);
    let chips = Layers::new(139, 12, 24, 4);
    let fine = Noise::new(149, 190, 190);
    move |u, v| {
        let w = warp.at(u, v);
        let layered = v * 8.0 + w * 2.0;
        let step = layered.fract();
        let lip = smooth(0.0, 0.09, step);

        // Overlapping cleaved stone plates give authentic fractured slate planes.
        let plate = flakes.at(u + w * 0.07, v + w * 0.05);
        let plate_edge = smooth(0.0, 0.12, plate.edge);
        let chip = chips.at(u, v);
        let grain = fine.at(u, v);

        let tone = (plate.id * 0.38 + chip * 0.42 + w * 0.2).clamp(0.0, 1.0);
        let mut color = mix([0.22, 0.25, 0.29], [0.49, 0.53, 0.58], tone);
        // Subtle mineral sheen highlight on raised fractured shelves.
        color = mix(color, [0.60, 0.63, 0.67], smooth(0.75, 0.95, step) * 0.28);
        // Deep shadows in cleft steps and flake borders.
        let crevice = lip * plate_edge;
        color = mix([0.11, 0.13, 0.16], color, crevice);

        Texel {
            height: step * 3.2 * lip + plate.id * 1.8 * plate_edge + chip * 1.4 + grain * 0.35,
            color,
            roughness: (0.72 + (1.0 - plate.id) * 0.16 + (1.0 - crevice) * 0.2 + grain * 0.08)
                .clamp(0.0, 1.0),
            occlusion: (0.35 + crevice * 0.65).clamp(0.3, 1.0),
        }
    }
}

fn metal() -> impl Fn(f32, f32) -> Texel {
    // Brushed/machined metal: subtle directional micro-scratches and faint patina.
    // Neutral bright albedo (~0.94..1.0) so the part's Color stays faithful.
    let brush_fine = Noise::new(211, 256, 12);
    let brush_med = Noise::new(223, 96, 6);
    let patina = Layers::new(227, 4, 4, 3);
    move |u, v| {
        let streak = brush_fine.at(u, v) * 0.6 + brush_med.at(u, v) * 0.4;
        let wear = patina.at(u, v);
        let albedo = 0.93 + streak * 0.05 + wear * 0.02;
        Texel {
            height: streak * 0.32 + wear * 0.1,
            color: [albedo, albedo, (albedo + 0.006).min(1.0)],
            roughness: (0.76 + (1.0 - streak) * 0.16 + (1.0 - wear) * 0.08).clamp(0.0, 1.0),
            occlusion: (0.93 + streak * 0.07).clamp(0.85, 1.0),
        }
    }
}

fn ice() -> impl Fn(f32, f32) -> Texel {
    // Crystalline frosted ice: internal Voronoi fractures, ridged frost veins,
    // and glossy-to-frosted roughness contrast.
    let crystals = Cellular::new(229, 8, 8);
    let micro_cells = Cellular::new(233, 24, 24);
    let frost = Layers::new(239, 5, 5, 4);
    let cracks = Layers::new(241, 6, 6, 4);
    move |u, v| {
        let f = frost.at(u, v);
        let c1 = crystals.at(u + f * 0.06, v + f * 0.06);
        let c2 = micro_cells.at(u, v);
        let crack = 1.0 - smooth(0.0, 0.055, c1.edge);
        let ridge = smooth(0.82, 0.96, cracks.ridged(u, v));
        let frost_patch = smooth(0.45, 0.82, f);

        let clear = [0.85, 0.94, 0.99];
        let frosted = [0.95, 0.98, 1.0];
        let mut color = mix(clear, frosted, frost_patch * 0.65 + c1.id * 0.2);
        // Bright white internal fracture lines.
        color = mix(
            color,
            [0.99, 1.0, 1.0],
            (crack * 0.7 + ridge * 0.45).min(1.0),
        );

        Texel {
            height: c1.id * 0.55 + (1.0 - c2.f1) * 0.3 - crack * 1.2 - ridge * 0.6,
            color,
            // Smooth glassy crystal faces with rougher frosted patches and cracks.
            roughness: (0.35 + frost_patch * 0.45 + crack * 0.25).clamp(0.15, 1.0),
            occlusion: (0.85 + (1.0 - crack * 0.25) * 0.15).clamp(0.65, 1.0),
        }
    }
}

fn rubber() -> impl Fn(f32, f32) -> Texel {
    // Fine molded tactile pebble grain with neutral matte albedo so Part Color tints cleanly.
    let pebbles = Cellular::new(251, 96, 96);
    let macro_var = Layers::new(257, 5, 5, 3);
    let micro = Noise::new(263, 240, 240);
    move |u, v| {
        let p = pebbles.at(u, v);
        let dome = (1.0 - smooth(0.15, 0.68, p.f1)).clamp(0.0, 1.0);
        let m = macro_var.at(u, v);
        let grain = micro.at(u, v);
        let tone = 0.86 + dome * 0.1 + m * 0.04;
        Texel {
            height: dome * 0.85 + grain * 0.2,
            color: [tone, tone, tone],
            roughness: (0.88 + (1.0 - dome) * 0.1 + grain * 0.04).clamp(0.0, 1.0),
            occlusion: (0.78 + dome * 0.22).clamp(0.7, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surfaces() -> impl Iterator<Item = (Kind, &'static Surface)> {
        Kind::ALL.into_iter().filter_map(|k| Some((k, of(k)?)))
    }

    #[test]
    fn the_textured_materials_have_maps_and_the_flat_ones_have_none() {
        let textured: Vec<Kind> = surfaces().map(|(kind, _)| kind).collect();
        assert_eq!(textured.len(), 12);
        for kind in [Kind::Plastic, Kind::SmoothPlastic, Kind::Glass, Kind::Neon] {
            assert!(of(kind).is_none());
        }
        for kind in [Kind::Metal, Kind::Ice, Kind::Rubber] {
            assert!(of(kind).is_some(), "{kind:?} should have a PBR surface");
        }
    }

    #[test]
    fn each_built_in_surface_looks_different() {
        let looks: Vec<&[u8]> = surfaces().map(|(_, s)| s.color.rgba()).collect();
        for (i, a) in looks.iter().enumerate() {
            for b in &looks[i + 1..] {
                // Maps differ in size; compare the part both have.
                let differing = a.iter().zip(b.iter()).filter(|(x, y)| x != y).count();
                assert!(
                    differing > a.len().min(b.len()) / 2,
                    "two surfaces look the same"
                );
            }
        }
    }

    #[test]
    fn maps_are_square_their_own_size_and_have_their_own_keys() {
        let mut keys = Vec::new();
        for (_, surface) in surfaces() {
            let (width, height) = surface.color.size();
            assert_eq!(width, height);
            for map in [&surface.color, &surface.normal, &surface.rough_ao] {
                assert_eq!(map.size(), (width, height));
                assert_eq!(map.rgba().len(), (width * height * 4) as usize);
                keys.push(map.key());
            }
        }
        let count = keys.len();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), count);
    }

    /// The linear average of a map's red, green and blue.
    fn average(rgba: &[u8]) -> [f32; 3] {
        let mut sum = [0.0f64; 3];
        for px in rgba.chunks_exact(4) {
            for (total, &byte) in sum.iter_mut().zip(px) {
                *total += f64::from(srgb_to_linear(f32::from(byte) / 255.0));
            }
        }
        let count = (rgba.len() / 4) as f64;
        sum.map(|total| (total / count) as f32)
    }

    #[test]
    fn a_material_never_changes_a_parts_colour_its_pattern_is_grey() {
        for (kind, surface) in surfaces() {
            for px in surface.color.rgba().chunks_exact(4) {
                assert!(
                    px[0] == px[1] && px[1] == px[2],
                    "{kind:?}'s pattern has a colour of its own: {px:?}"
                );
            }
            // The project upgrade counts on it (`colour_kept_from_format_6`).
            let [grey, ..] = average(surface.color.rgba());
            let wanted = kind.pattern_average().unwrap();
            assert!(
                (grey - wanted).abs() < 0.015,
                "{kind:?}'s pattern averages {grey}, not {wanted}: a part of it shows another shade"
            );
        }
    }

    #[test]
    fn patterns_with_joints_keep_them_lined_up_and_the_rest_are_shuffled() {
        for (kind, surface) in surfaces() {
            let jointed = matches!(
                kind,
                Kind::WoodPlanks | Kind::Brick | Kind::Fabric | Kind::Slate
            );
            assert_eq!(surface.variety.shuffle == 0.0, jointed, "{kind:?}");
            assert!(surface.variety.patches > 0.0, "{kind:?} has no patches");
        }
    }

    #[test]
    fn the_photographed_maps_tile_without_a_seam() {
        // Going from a map's last column to its first (and its last row to
        // its first) is no bigger a step than between two columns (rows)
        // inside it. A plank's joint may fall on the edge, so the seam is
        // measured against the biggest step inside, not a typical one.
        for kind in [Kind::Wood, Kind::WoodPlanks, Kind::Brick, Kind::Sand] {
            let surface = of(kind).unwrap();
            let (size, _) = surface.color.size();
            let size = size as usize;
            let grey = |x: usize, y: usize| f32::from(surface.color.rgba()[(y * size + x) * 4]);
            for across in [true, false] {
                let at = |line: usize, i: usize| if across { grey(line, i) } else { grey(i, line) };
                let step = |a: usize, b: usize| {
                    (0..size).map(|i| (at(a, i) - at(b, i)).abs()).sum::<f32>() / size as f32
                };
                let seam = step(size - 1, 0);
                let biggest_inside = (0..size - 1)
                    .map(|line| step(line, line + 1))
                    .fold(0.0, f32::max);
                assert!(
                    seam <= biggest_inside * 1.1 + 2.0,
                    "{kind:?}: a seam of {seam} where the biggest step inside is {biggest_inside}"
                );
            }
        }
    }

    #[test]
    fn noise_and_cellular_wrap_around_so_tiles_meet() {
        let noise = Layers::new(5, 4, 4, 3);
        let cells = Cellular::new(7, 6, 6);
        for i in 0..32 {
            let t = i as f32 / 32.0;
            assert!((noise.at(0.0, t) - noise.at(1.0, t)).abs() < 1e-4);
            assert!((noise.at(t, 0.0) - noise.at(t, 1.0)).abs() < 1e-4);
            let a = cells.at(0.0, t);
            let b = cells.at(1.0, t);
            assert!((a.f1 - b.f1).abs() < 1e-4);
            assert!((a.edge - b.edge).abs() < 1e-4);
            let c = cells.at(t, 0.0);
            let d = cells.at(t, 1.0);
            assert!((c.f1 - d.f1).abs() < 1e-4);
            assert!((c.edge - d.edge).abs() < 1e-4);
        }
    }
}
