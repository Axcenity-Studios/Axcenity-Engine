//! A terrain's saved files, as bytes (`project` reads and writes them).
//!
//! Each Terrain saves to its own folder (its `DataFolder`):
//!
//! - `terrain.json`: the format version, the grid's size, and the generator
//!   settings that made it, if any.
//! - `heights.png`: a 16-bit greyscale heightmap, black at the bottom of
//!   the height range and white at the top. Any image editor or landscape
//!   tool can read and write it.
//! - `paint-1-4.png` and `paint-5-8.png`: the hand-painted weights of
//!   layers 1 to 4 and 5 to 8, one per colour channel (red, green, blue,
//!   alpha). Missing files mean nothing is painted.
//! - `grass-mown.png`: how far the grass is mown, 8-bit greyscale, black
//!   for its full height and white for cut to nothing. Written only when
//!   some is; missing means none (an older engine shows it full height).
//! - `grass-thinned.png`: how much of the grass was taken away by hand,
//!   8-bit greyscale, black where all of it grows and white where none
//!   does. Written only when some is; missing means none (an older engine
//!   grows it all).
//! - `foliage.json`: painted plants, props, and models, with whether each
//!   collides. Missing means none. An extra file, so older engines ignore
//!   it and this engine does not bump the terrain format.
//! - `holes.png`: the cells cut out of the surface (procedural worlds PW7),
//!   8-bit greyscale, white at a cell's first corner where it's a hole.
//!   Written only when there are holes; missing means none. An extra file
//!   too (an older engine shows the holes filled in).
//! - `water.png`: the painted water (the Water brush), 16-bit greyscale:
//!   black where a cell holds none, otherwise its level, from just above
//!   black at the bottom of the height range to white at the top. Written
//!   only when there's some; an extra file (an older engine shows none).
//! - `roads-ground.bin` and `roads-foliage.json`: the ground under its
//!   roads as it was before them (`axcenity_core::kept_ground`), so a road
//!   taken away puts it back: each sample a road changed, by index, with
//!   its height, paint, mown grass and hole before and as laid, and the
//!   painted plants and trees the roads took away (as `foliage.json`).
//!   Extra files, written only when there's some; missing, a road taken
//!   away smooths its banks instead.
//! - `water-dug.bin`: the ground the Lake brush dug its ponds into, as it
//!   was before (`TerrainData::undug`), so taking their water away fills
//!   back only what it dug: each sample by index with its height then.
//!   An extra file, written only when there's some; missing, taking the
//!   water away fills nothing in.
//! - `removed-plants.json`: the spots where the scatter rules placed a
//!   plant that was deleted or moved by hand, which they leave empty
//!   (`axcenity_core::RemovedPlant`). An extra file, written only when
//!   there are some; an older engine puts those plants back.

use std::io::Cursor;

use axcenity_core::kept_ground::{GroundSample, KeptGround, KeptSample};
use axcenity_core::{
    FoliageInstance, FoliagePlant, FoliageProp, FoliageSource, MAX_FOLIAGE_INSTANCES,
    MAX_GRASS_TYPES, MAX_TERRAIN_LAYERS, NO_WATER, PaintWeights, RemovedPlant, TerrainData,
    valid_terrain_size,
};
use serde::{Deserialize, Serialize};

pub const TERRAIN_FORMAT_VERSION: u32 = 1;
pub const MANIFEST_FILE: &str = "terrain.json";
pub const HEIGHTS_FILE: &str = "heights.png";
pub const PAINT_FILES: [&str; 2] = ["paint-1-4.png", "paint-5-8.png"];
pub const FOLIAGE_FILE: &str = "foliage.json";
pub const HOLES_FILE: &str = "holes.png";
pub const WATER_FILE: &str = "water.png";
/// Painted grass: types 1 to 4, then 5 to 8, as the RGBA of two images
/// (written only when some grass is painted).
pub const GRASS_FILES: [&str; 2] = ["grass-1-4.png", "grass-5-8.png"];
/// How far the grass is mown (written only when some is).
pub const MOWN_FILE: &str = "grass-mown.png";
/// How much of the grass is thinned (written only when some is).
pub const THINNED_FILE: &str = "grass-thinned.png";
/// The ground under its roads as it was before them
/// (`axcenity_core::kept_ground`): the samples, and the painted plants and
/// trees the roads took away. Written only when there's some.
pub const KEPT_GROUND_FILE: &str = "roads-ground.bin";
pub const KEPT_FOLIAGE_FILE: &str = "roads-foliage.json";
/// The spots the scatter rules leave empty (written only when there are
/// some).
pub const REMOVED_PLANTS_FILE: &str = "removed-plants.json";
/// The ground the Lake brush dug into, as it was (written only when
/// there's some).
pub const UNDUG_FILE: &str = "water-dug.bin";
/// What an [`UNDUG_FILE`] starts with.
const UNDUG_MAGIC: &[u8; 4] = b"AXWD";
/// What a [`KEPT_GROUND_FILE`] starts with.
const KEPT_MAGIC: &[u8; 4] = b"AXRG";

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("`{file}` is missing")]
    Missing { file: &'static str },
    #[error("`{file}` isn't a valid terrain file: {message}")]
    Invalid { file: &'static str, message: String },
    #[error(
        "`{MANIFEST_FILE}` is from terrain format {0}, but this engine only understands up to {TERRAIN_FORMAT_VERSION}; update Axcenity to open it"
    )]
    TooNew(u32),
}

fn invalid(file: &'static str) -> impl Fn(String) -> FileError {
    move |message| FileError::Invalid { file, message }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format_version: u32,
    size_x: usize,
    size_z: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    generation: Option<serde_json::Value>,
}

#[derive(Serialize, Deserialize)]
struct FoliageFile {
    instances: Vec<FoliageRecord>,
}

#[derive(Serialize, Deserialize)]
struct FoliageRecord {
    kind: String,
    name: String,
    x: f32,
    z: f32,
    yaw: f32,
    scale: f32,
    #[serde(default)]
    collide: bool,
    /// 0 (upright) to 1 (square to the ground). Left out when 0, so files
    /// written before it had a value read the same.
    #[serde(default, skip_serializing_if = "is_zero")]
    lean: f32,
    /// Units lowered into the ground; left out when 0.
    #[serde(default, skip_serializing_if = "is_zero")]
    sink: f32,
    /// Whether it casts a shadow; left out when it does.
    #[serde(default = "casts", skip_serializing_if = "is_true")]
    shadow: bool,
}

/// `removed-plants.json`.
#[derive(Serialize, Deserialize)]
struct RemovedFile {
    spots: Vec<RemovedRecord>,
}

#[derive(Serialize, Deserialize)]
struct RemovedRecord {
    kind: String,
    name: String,
    x: f32,
    z: f32,
}

fn casts() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

/// Every file of `data`, by name, ready to write. The same terrain always
/// gives the same bytes.
pub fn encode(data: &TerrainData) -> Vec<(&'static str, Vec<u8>)> {
    let (size_x, size_z) = data.size();
    let manifest = Manifest {
        format_version: TERRAIN_FORMAT_VERSION,
        size_x,
        size_z,
        generation: data
            .generation
            .as_deref()
            .and_then(|text| serde_json::from_str(text).ok()),
    };
    let mut text = serde_json::to_string_pretty(&manifest).expect("plain numbers");
    text.push('\n');
    let mut files = vec![
        (MANIFEST_FILE, text.into_bytes()),
        (HEIGHTS_FILE, encode_heights(size_x, size_z, data.heights())),
    ];
    for (half, name) in PAINT_FILES.into_iter().enumerate() {
        let pixels: Vec<u8> = data
            .paint()
            .iter()
            .flat_map(|weights| weights[half * 4..half * 4 + 4].to_vec())
            .collect();
        files.push((
            name,
            encode_png(
                size_x,
                size_z,
                &pixels,
                png::ColorType::Rgba,
                png::BitDepth::Eight,
            ),
        ));
    }
    if !data.foliage().is_empty() {
        files.push((FOLIAGE_FILE, encode_foliage(data.foliage())));
    }
    if data.has_holes() {
        let pixels: Vec<u8> = data
            .holes()
            .iter()
            .map(|&hole| if hole { 255 } else { 0 })
            .collect();
        files.push((
            HOLES_FILE,
            encode_png(
                size_x,
                size_z,
                &pixels,
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
            ),
        ));
    }
    if data.has_water() {
        files.push((WATER_FILE, encode_water(size_x, size_z, data.water())));
    }
    if data.has_grass() {
        for (half, name) in GRASS_FILES.into_iter().enumerate() {
            let pixels: Vec<u8> = data
                .grass()
                .iter()
                .flat_map(|weights| weights[half * 4..half * 4 + 4].to_vec())
                .collect();
            files.push((
                name,
                encode_png(
                    size_x,
                    size_z,
                    &pixels,
                    png::ColorType::Rgba,
                    png::BitDepth::Eight,
                ),
            ));
        }
    }
    if data.has_mown() {
        files.push((
            MOWN_FILE,
            encode_png(
                size_x,
                size_z,
                data.mown(),
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
            ),
        ));
    }
    if data.has_thinned() {
        files.push((
            THINNED_FILE,
            encode_png(
                size_x,
                size_z,
                data.thinned(),
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
            ),
        ));
    }
    let kept = data.kept_ground();
    if !kept.samples.is_empty() {
        files.push((KEPT_GROUND_FILE, encode_kept(kept)));
    }
    if !kept.foliage.is_empty() {
        files.push((KEPT_FOLIAGE_FILE, encode_foliage(&kept.foliage)));
    }
    if !data.removed_plants().is_empty() {
        files.push((REMOVED_PLANTS_FILE, encode_removed(data.removed_plants())));
    }
    if !data.undug().is_empty() {
        files.push((UNDUG_FILE, encode_undug(data.undug())));
    }
    files
}

/// The dug samples as bytes: the magic, a version (1), how many, then
/// each one's index (u32) and height (f32), little-endian.
fn encode_undug(undug: &std::collections::BTreeMap<u32, f32>) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(9 + undug.len() * 8);
    bytes.extend_from_slice(UNDUG_MAGIC);
    bytes.push(1);
    bytes.extend_from_slice(&(undug.len() as u32).to_le_bytes());
    for (index, height) in undug {
        bytes.extend_from_slice(&index.to_le_bytes());
        bytes.extend_from_slice(&height.to_le_bytes());
    }
    bytes
}

/// The samples [`encode_undug`] wrote, for a terrain of `count` samples.
fn decode_undug(
    bytes: &[u8],
    count: usize,
) -> Result<std::collections::BTreeMap<u32, f32>, String> {
    let short = || "it's cut short".to_owned();
    let header = bytes.get(..9).ok_or_else(short)?;
    if &header[..4] != UNDUG_MAGIC {
        return Err("it doesn't start as one".to_owned());
    }
    if header[4] != 1 {
        return Err(format!(
            "it's version {}, newer than this engine",
            header[4]
        ));
    }
    let samples = u32::from_le_bytes(header[5..9].try_into().expect("4 bytes")) as usize;
    let body = &bytes[9..];
    if body.len() != samples.checked_mul(8).ok_or_else(short)? {
        return Err(short());
    }
    let mut undug = std::collections::BTreeMap::new();
    for chunk in body.chunks_exact(8) {
        let index = u32::from_le_bytes(chunk[..4].try_into().expect("4 bytes"));
        let height = f32::from_le_bytes(chunk[4..].try_into().expect("4 bytes"));
        if index as usize >= count {
            return Err(format!("sample {index} is off the terrain"));
        }
        if !height.is_finite() {
            return Err(format!("sample {index}'s height isn't a number"));
        }
        undug.insert(index, height.clamp(0.0, 1.0));
    }
    Ok(undug)
}

/// The removed spots as JSON: `{"spots": [{"kind", "name", "x", "z"}]}`,
/// named as `foliage.json` names its plants.
fn encode_removed(removed: &[RemovedPlant]) -> Vec<u8> {
    let file = RemovedFile {
        spots: removed
            .iter()
            .map(|spot| RemovedRecord {
                kind: spot.source.kind_key().to_owned(),
                name: source_name(&spot.source),
                x: spot.x,
                z: spot.z,
            })
            .collect(),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("plain numbers and strings");
    text.push('\n');
    text.into_bytes()
}

/// The spots in a `removed-plants.json`; ones naming nothing known, or
/// standing nowhere, are left out.
fn decode_removed(bytes: &[u8]) -> Result<Vec<RemovedPlant>, String> {
    let file: RemovedFile = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    Ok(file
        .spots
        .into_iter()
        .filter(|record| record.x.is_finite() && record.z.is_finite())
        .filter_map(|record| {
            Some(RemovedPlant {
                source: source_of(&record.kind, record.name)?,
                x: record.x,
                z: record.z,
            })
        })
        .collect())
}

/// How `foliage.json` names a plant's source.
fn source_name(source: &FoliageSource) -> String {
    match source {
        FoliageSource::Model(path) => path.clone(),
        other => other.name().to_owned(),
    }
}

/// The source `foliage.json`'s `kind` and `name` stand for, if known.
fn source_of(kind: &str, name: String) -> Option<FoliageSource> {
    match kind {
        "plant" => FoliagePlant::from_name(&name).map(FoliageSource::Plant),
        "prop" => FoliageProp::from_name(&name).map(FoliageSource::Prop),
        "model" if !name.is_empty() => Some(FoliageSource::Model(name)),
        _ => None,
    }
}

/// The kept samples, little-endian: [`KEPT_MAGIC`], a version (1), how
/// many layers each paint has, how many samples, then each sample's index
/// and its ground before and as laid (height, paint, mown, 1 for a hole).
fn encode_kept(kept: &KeptGround) -> Vec<u8> {
    let mut bytes =
        Vec::with_capacity(10 + kept.samples.len() * (4 + 2 * (6 + MAX_TERRAIN_LAYERS)));
    bytes.extend_from_slice(KEPT_MAGIC);
    bytes.push(1);
    bytes.push(MAX_TERRAIN_LAYERS as u8);
    bytes.extend_from_slice(&(kept.samples.len() as u32).to_le_bytes());
    for (index, sample) in &kept.samples {
        bytes.extend_from_slice(&index.to_le_bytes());
        for ground in [sample.before, sample.laid] {
            bytes.extend_from_slice(&ground.height.to_le_bytes());
            bytes.extend_from_slice(&ground.paint);
            bytes.push(ground.mown);
            bytes.push(u8::from(ground.hole));
        }
    }
    bytes
}

/// The samples [`encode_kept`] wrote, for a terrain of `count` samples.
fn decode_kept(bytes: &[u8], count: usize) -> Result<KeptGround, String> {
    let short = || "it's cut short".to_owned();
    let header = bytes.get(..10).ok_or_else(short)?;
    if &header[..4] != KEPT_MAGIC {
        return Err("it doesn't start as one".to_owned());
    }
    if header[4] != 1 {
        return Err(format!(
            "it's version {}, newer than this engine",
            header[4]
        ));
    }
    let layers = usize::from(header[5]);
    let samples = u32::from_le_bytes(header[6..10].try_into().expect("4 bytes")) as usize;
    let ground_size = 4 + layers + 2;
    let record = 4 + 2 * ground_size;
    let body = &bytes[10..];
    if body.len() != samples.checked_mul(record).ok_or_else(short)? {
        return Err(short());
    }
    let mut kept = KeptGround::default();
    for chunk in body.chunks_exact(record) {
        let index = u32::from_le_bytes(chunk[..4].try_into().expect("4 bytes"));
        if index as usize >= count {
            return Err(format!("sample {index} is off the terrain"));
        }
        let ground = |at: &[u8]| {
            let mut paint = [0u8; MAX_TERRAIN_LAYERS];
            for (slot, &weight) in paint.iter_mut().zip(&at[4..4 + layers]) {
                *slot = weight;
            }
            keep_paint_in_range(&mut paint);
            GroundSample {
                height: f32::from_le_bytes(at[..4].try_into().expect("4 bytes")).clamp(0.0, 1.0),
                paint,
                mown: at[4 + layers],
                hole: at[5 + layers] != 0,
            }
        };
        let before = ground(&chunk[4..4 + ground_size]);
        let laid = ground(&chunk[4 + ground_size..]);
        kept.samples.insert(index, KeptSample { before, laid });
    }
    Ok(kept)
}

/// Painted water levels as a 16-bit greyscale PNG: 0 for none, otherwise
/// 1 (the bottom) to 65535 (the top).
fn encode_water(size_x: usize, size_z: usize, water: &[f32]) -> Vec<u8> {
    let bytes: Vec<u8> = water
        .iter()
        .flat_map(|&level| {
            let value = if level == NO_WATER {
                0
            } else {
                1 + (level.clamp(0.0, 1.0) * 65534.0).round() as u16
            };
            value.to_be_bytes()
        })
        .collect();
    encode_png(
        size_x,
        size_z,
        &bytes,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
    )
}

/// The levels [`encode_water`] wrote, from an image's 0-to-1 values.
fn decode_water(values: &[f32]) -> Vec<f32> {
    values
        .iter()
        .map(|&value| {
            let value = (value * 65535.0).round();
            if value < 1.0 {
                NO_WATER
            } else {
                (value - 1.0) / 65534.0
            }
        })
        .collect()
}

fn encode_foliage(foliage: &[FoliageInstance]) -> Vec<u8> {
    let file = FoliageFile {
        instances: foliage.iter().map(foliage_record).collect(),
    };
    let mut text = serde_json::to_string_pretty(&file).expect("plain numbers and strings");
    text.push('\n');
    text.into_bytes()
}

fn foliage_record(instance: &FoliageInstance) -> FoliageRecord {
    FoliageRecord {
        kind: instance.source.kind_key().to_owned(),
        name: source_name(&instance.source),
        x: instance.x,
        z: instance.z,
        yaw: instance.yaw,
        scale: instance.scale,
        collide: instance.collide,
        lean: instance.lean,
        sink: instance.sink,
        shadow: instance.shadow,
    }
}

/// The painted plants in a `foliage.json`, at most [`MAX_FOLIAGE_INSTANCES`]
/// of them. `notes` gets a line when some are left out for that.
fn decode_foliage(bytes: &[u8], notes: &mut Vec<String>) -> Result<Vec<FoliageInstance>, String> {
    let file: FoliageFile = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    let written = file.instances.len();
    if written > MAX_FOLIAGE_INSTANCES {
        notes.push(format!(
            "`{FOLIAGE_FILE}` has {written} painted plants, but a terrain keeps at most \
             {MAX_FOLIAGE_INSTANCES}, so the last {} were left out (a ScatterRule places more)",
            written - MAX_FOLIAGE_INSTANCES
        ));
    }
    let mut instances = Vec::new();
    for record in file.instances {
        if instances.len() >= MAX_FOLIAGE_INSTANCES {
            break;
        }
        let Some(source) = source_of(&record.kind, record.name) else {
            continue;
        };
        instances.push(FoliageInstance {
            source,
            x: record.x,
            z: record.z,
            yaw: record.yaw,
            scale: record.scale.max(0.01),
            collide: record.collide,
            lean: if record.lean.is_finite() {
                record.lean.clamp(0.0, 1.0)
            } else {
                0.0
            },
            sink: if record.sink.is_finite() {
                record.sink
            } else {
                0.0
            },
            shadow: record.shadow,
        });
    }
    Ok(instances)
}

/// A terrain from its files, read by `read` (which gives `None` for a
/// missing file). What it had to leave out without failing goes unreported:
/// [`decode_reporting`] says.
pub fn decode(read: impl FnMut(&str) -> Option<Vec<u8>>) -> Result<TerrainData, FileError> {
    decode_reporting(read, &mut Vec::new())
}

/// [`decode`], adding a line to `notes` for each thing it left out but loaded
/// without: painted plants past [`MAX_FOLIAGE_INSTANCES`], or a `foliage.json`
/// it couldn't read (the terrain then loads with no painted plants).
pub fn decode_reporting(
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
    notes: &mut Vec<String>,
) -> Result<TerrainData, FileError> {
    let manifest = read(MANIFEST_FILE).ok_or(FileError::Missing {
        file: MANIFEST_FILE,
    })?;
    let manifest: Manifest = serde_json::from_slice(&manifest)
        .map_err(|error| invalid(MANIFEST_FILE)(error.to_string()))?;
    if manifest.format_version > TERRAIN_FORMAT_VERSION {
        return Err(FileError::TooNew(manifest.format_version));
    }
    let heights = read(HEIGHTS_FILE).ok_or(FileError::Missing { file: HEIGHTS_FILE })?;
    let image = decode_image(&heights).map_err(invalid(HEIGHTS_FILE))?;
    if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
        return Err(invalid(HEIGHTS_FILE)(format!(
            "it's {} × {}, but `{MANIFEST_FILE}` says {} × {}",
            image.width, image.height, manifest.size_x, manifest.size_z
        )));
    }
    let count = manifest.size_x * manifest.size_z;
    let mut paint = vec![[0u8; MAX_TERRAIN_LAYERS]; count];
    for (half, name) in PAINT_FILES.into_iter().enumerate() {
        let Some(bytes) = read(name) else {
            continue;
        };
        let image = decode_image(&bytes).map_err(invalid(name))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(name)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        for (sample, channels) in paint.iter_mut().zip(image.rgba8.as_chunks::<4>().0) {
            sample[half * 4..half * 4 + 4].copy_from_slice(channels);
        }
    }
    for sample in &mut paint {
        keep_paint_in_range(sample);
    }
    let mut data = TerrainData::from_parts(manifest.size_x, manifest.size_z, image.values, paint)
        .map_err(|error| invalid(MANIFEST_FILE)(error.to_string()))?;
    data.generation = manifest.generation.map(|value| value.to_string());
    if let Some(bytes) = read(FOLIAGE_FILE) {
        match decode_foliage(&bytes, notes) {
            Ok(foliage) => data.load_foliage(foliage),
            Err(error) => notes.push(format!(
                "`{FOLIAGE_FILE}` couldn't be read ({error}), so the terrain has no painted plants"
            )),
        }
    }
    if let Some(bytes) = read(REMOVED_PLANTS_FILE) {
        match decode_removed(&bytes) {
            Ok(removed) => data.load_removed_plants(removed),
            Err(error) => notes.push(format!(
                "`{REMOVED_PLANTS_FILE}` couldn't be read ({error}), so the scatter rules put back \
                 the plants deleted by hand"
            )),
        }
    }
    if let Some(bytes) = read(HOLES_FILE) {
        let image = decode_image(&bytes).map_err(invalid(HOLES_FILE))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(HOLES_FILE)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        data.load_holes(image.values.iter().map(|&value| value > 0.5).collect());
    }
    if let Some(bytes) = read(WATER_FILE) {
        let image = decode_image(&bytes).map_err(invalid(WATER_FILE))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(WATER_FILE)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        data.load_water(decode_water(&image.values));
    }
    let mut grass = Vec::new();
    for (half, name) in GRASS_FILES.into_iter().enumerate() {
        let Some(bytes) = read(name) else {
            continue;
        };
        let image = decode_image(&bytes).map_err(invalid(name))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(name)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        if grass.is_empty() {
            grass = vec![[0u8; MAX_GRASS_TYPES]; count];
        }
        for (sample, channels) in grass.iter_mut().zip(image.rgba8.as_chunks::<4>().0) {
            sample[half * 4..half * 4 + 4].copy_from_slice(channels);
        }
    }
    data.load_grass(grass);
    if let Some(bytes) = read(MOWN_FILE) {
        let image = decode_image(&bytes).map_err(invalid(MOWN_FILE))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(MOWN_FILE)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        data.load_mown(
            image
                .rgba8
                .as_chunks::<4>()
                .0
                .iter()
                .map(|rgba| rgba[0])
                .collect(),
        );
    }
    if let Some(bytes) = read(THINNED_FILE) {
        let image = decode_image(&bytes).map_err(invalid(THINNED_FILE))?;
        if (image.width, image.height) != (manifest.size_x, manifest.size_z) {
            return Err(invalid(THINNED_FILE)(
                "its size doesn't match the heightmap".to_owned(),
            ));
        }
        data.load_thinned(
            image
                .rgba8
                .as_chunks::<4>()
                .0
                .iter()
                .map(|rgba| rgba[0])
                .collect(),
        );
    }
    // The ground under its roads from before them: without it, a road
    // taken away smooths its banks instead, so a damaged file is noted,
    // not refused.
    let mut kept = KeptGround::default();
    if let Some(bytes) = read(KEPT_GROUND_FILE) {
        match decode_kept(&bytes, count) {
            Ok(samples) => kept = samples,
            Err(error) => notes.push(format!(
                "`{KEPT_GROUND_FILE}` couldn't be read ({error}), so roads taken away smooth \
                 their banks instead of putting the ground back as it was"
            )),
        }
    }
    if let Some(bytes) = read(KEPT_FOLIAGE_FILE) {
        match decode_foliage(&bytes, notes) {
            Ok(foliage) => kept.foliage = foliage,
            Err(error) => notes.push(format!(
                "`{KEPT_FOLIAGE_FILE}` couldn't be read ({error}), so roads taken away don't \
                 put back the plants they cleared"
            )),
        }
    }
    if !kept.is_empty() {
        *data.kept_ground_mut() = kept;
    }
    // Missing or damaged, taking a pond's water away fills nothing in, so
    // it's noted, not refused.
    if let Some(bytes) = read(UNDUG_FILE) {
        match decode_undug(&bytes, count) {
            Ok(undug) => *data.undug_mut() = undug,
            Err(error) => notes.push(format!(
                "`{UNDUG_FILE}` couldn't be read ({error}), so taking a dug pond's water away \
                 leaves its hollow"
            )),
        }
    }
    Ok(data)
}

/// Paint edited elsewhere may add up to more than 255: scale it back.
fn keep_paint_in_range(sample: &mut PaintWeights) {
    let total: u32 = sample.iter().map(|&w| u32::from(w)).sum();
    if total > 255 {
        for weight in sample.iter_mut() {
            *weight = (u32::from(*weight) * 255 / total) as u8;
        }
    }
}

/// Heights from 0 to 1 as a 16-bit greyscale PNG.
pub fn encode_heights(size_x: usize, size_z: usize, heights: &[f32]) -> Vec<u8> {
    let bytes: Vec<u8> = heights
        .iter()
        .flat_map(|h| ((h.clamp(0.0, 1.0) * 65535.0).round() as u16).to_be_bytes())
        .collect();
    encode_png(
        size_x,
        size_z,
        &bytes,
        png::ColorType::Grayscale,
        png::BitDepth::Sixteen,
    )
}

fn encode_png(
    width: usize,
    height: usize,
    data: &[u8],
    color: png::ColorType,
    depth: png::BitDepth,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
    encoder.set_color(color);
    encoder.set_depth(depth);
    let mut writer = encoder
        .write_header()
        .expect("writing into memory can't fail");
    writer
        .write_image_data(data)
        .expect("the data matches the size");
    drop(writer);
    out
}

/// An image read for its first channel (as heights) and as 8-bit RGBA.
pub struct DecodedImage {
    pub width: usize,
    pub height: usize,
    /// The first channel, 0 to 1 (16-bit images keep their precision).
    pub values: Vec<f32>,
    pub rgba8: Vec<u8>,
}

/// Reads a PNG of any kind: greyscale or colour, 8 or 16 bits. Heightmaps
/// from other tools come in as their first channel.
pub fn decode_image(bytes: &[u8]) -> Result<DecodedImage, String> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
    let size = reader
        .output_buffer_size()
        .ok_or("the image is too large")?;
    let mut buffer = vec![0; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|error| error.to_string())?;
    let (width, height) = (info.width as usize, info.height as usize);
    if !valid_terrain_size(width, height) {
        return Err(format!(
            "a {width} × {height} image is too small or too large for a terrain"
        ));
    }
    let channels = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("palette images aren't supported".to_owned()),
    };
    let wide = info.bit_depth == png::BitDepth::Sixteen;
    let bytes_per = if wide { 2 } else { 1 };
    let stride = info.line_size;
    let mut values = Vec::with_capacity(width * height);
    let mut rgba8 = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        let line = &buffer[row * stride..row * stride + width * channels * bytes_per];
        for pixel in line.chunks_exact(channels * bytes_per) {
            let channel = |c: usize| -> (f32, u8) {
                if wide {
                    let v = u16::from_be_bytes([pixel[c * 2], pixel[c * 2 + 1]]);
                    (v as f32 / 65535.0, (v >> 8) as u8)
                } else {
                    (pixel[c] as f32 / 255.0, pixel[c])
                }
            };
            values.push(channel(0).0);
            let rgba = match channels {
                1 => [channel(0).1, channel(0).1, channel(0).1, 255],
                2 => [channel(0).1, channel(0).1, channel(0).1, channel(1).1],
                3 => [channel(0).1, channel(1).1, channel(2).1, 255],
                _ => [channel(0).1, channel(1).1, channel(2).1, channel(3).1],
            };
            rgba8.extend_from_slice(&rgba);
        }
    }
    Ok(DecodedImage {
        width,
        height,
        values,
        rgba8,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn sample_terrain() -> TerrainData {
        let mut data = TerrainData::flat(17, 9, 0.0).unwrap();
        let all = data.bounds();
        let (heights, paint) = data.both_mut_in(all);
        for (i, h) in heights.iter_mut().enumerate() {
            *h = i as f32 / 152.0;
        }
        paint[5] = [10, 20, 30, 40, 50, 60, 0, 45];
        data.generation = Some(r#"{"seed":7}"#.to_owned());
        data.foliage_mut().push(axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Plant(axcenity_core::FoliagePlant::Grass),
            x: 3.5,
            z: 1.25,
            yaw: 0.4,
            scale: 1.1,
            collide: true,
            shadow: true,
            lean: 0.0,
            sink: 0.0,
        });
        data
    }

    #[test]
    fn a_terrain_saves_and_loads_the_same() {
        let data = sample_terrain();
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.size(), data.size());
        for (a, b) in loaded.heights().iter().zip(data.heights()) {
            assert!((a - b).abs() <= 0.5 / 65535.0 + 1e-7);
        }
        assert_eq!(loaded.paint(), data.paint());
        assert_eq!(loaded.foliage(), data.foliage());
        assert_eq!(loaded.generation.as_deref(), Some(r#"{"seed":7}"#));
        // Saving the loaded one gives the same files.
        let again: HashMap<&str, Vec<u8>> = encode(&loaded).into_iter().collect();
        assert_eq!(again, files);
    }

    #[test]
    fn the_ground_a_pond_was_dug_into_saves_only_when_there_is_some_and_loads_the_same() {
        let mut data = sample_terrain();
        let names = |data: &TerrainData| -> Vec<&str> {
            encode(data).into_iter().map(|(name, _)| name).collect()
        };
        assert!(!names(&data).contains(&UNDUG_FILE));
        data.undug_mut().insert(7, 0.25);
        data.undug_mut().insert(40, 0.5);
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        assert!(files.contains_key(UNDUG_FILE));
        let mut notes = Vec::new();
        let loaded = decode_reporting(|name| files.get(name).cloned(), &mut notes).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(loaded.undug(), data.undug());
        // Damaged, it loads with none and says so.
        let mut notes = Vec::new();
        let broken = decode_reporting(
            |name| {
                if name == UNDUG_FILE {
                    Some(b"AXWD".to_vec())
                } else {
                    files.get(name).cloned()
                }
            },
            &mut notes,
        )
        .unwrap();
        assert!(broken.undug().is_empty());
        assert_eq!(notes.len(), 1, "{notes:?}");
    }

    #[test]
    fn the_ground_kept_from_before_roads_saves_only_when_there_is_some_and_loads_the_same() {
        use axcenity_core::kept_ground::{GroundSample, KeptSample};
        let mut data = sample_terrain();
        let names = |data: &TerrainData| -> Vec<&str> {
            encode(data).into_iter().map(|(name, _)| name).collect()
        };
        assert!(!names(&data).contains(&KEPT_GROUND_FILE));
        assert!(!names(&data).contains(&KEPT_FOLIAGE_FILE));
        let tree = data.foliage()[0].clone();
        let kept = data.kept_ground_mut();
        kept.samples.insert(
            40,
            KeptSample {
                before: GroundSample {
                    height: 0.25,
                    paint: [0, 200, 0, 0, 0, 0, 0, 0],
                    mown: 0,
                    hole: false,
                },
                laid: GroundSample {
                    height: 0.3,
                    paint: [255, 0, 0, 0, 0, 0, 0, 0],
                    mown: 90,
                    hole: true,
                },
            },
        );
        kept.foliage.push(tree);
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.kept_ground(), data.kept_ground());
        // Damaged, it's left out with a note, and the terrain still opens.
        let mut notes = Vec::new();
        let loaded = decode_reporting(
            |name| match name {
                KEPT_GROUND_FILE => Some(b"AXRG".to_vec()),
                _ => files.get(name).cloned(),
            },
            &mut notes,
        )
        .unwrap();
        assert!(loaded.kept_ground().samples.is_empty());
        assert!(
            notes.iter().any(|note| note.contains(KEPT_GROUND_FILE)),
            "{notes:?}"
        );
    }

    #[test]
    fn painted_grass_saves_only_when_there_is_some_and_loads_the_same() {
        let mut data = TerrainData::flat(17, 17, 0.5).unwrap();
        let names = |data: &TerrainData| -> Vec<&str> {
            encode(data).into_iter().map(|(name, _)| name).collect()
        };
        assert!(!names(&data).iter().any(|name| GRASS_FILES.contains(name)));
        let (size_x, _) = data.size();
        let grass = data.grass_mut_in(data.bounds());
        grass[4 * size_x + 3] = [0, 120, 0, 0, 0, 90, 0, 0];
        grass[9 * size_x + 12] = [0, 0, 0, 0, 0, 0, 0, 255];
        assert!(GRASS_FILES.iter().all(|name| names(&data).contains(name)));
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.grass(), data.grass());
        // A terrain saved before grass could be painted loads with none.
        let older = decode(|name| {
            (!GRASS_FILES.contains(&name))
                .then(|| files.get(name).cloned())
                .flatten()
        })
        .unwrap();
        assert!(older.grass().is_empty());
    }

    #[test]
    fn thinned_grass_saves_only_when_there_is_some_and_loads_the_same() {
        let mut data = TerrainData::flat(17, 17, 0.5).unwrap();
        let written =
            |data: &TerrainData| encode(data).iter().any(|(name, _)| *name == THINNED_FILE);
        assert!(!written(&data));
        let (size_x, _) = data.size();
        let thinned = data.thinned_mut_in(data.bounds());
        thinned[4 * size_x + 3] = 128;
        thinned[9 * size_x + 12] = 255;
        assert!(written(&data));
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.thinned(), data.thinned());
        // A terrain saved before grass could be thinned loads with none.
        let older = decode(|name| {
            (name != THINNED_FILE)
                .then(|| files.get(name).cloned())
                .flatten()
        })
        .unwrap();
        assert!(older.thinned().is_empty());
    }

    #[test]
    fn mown_grass_saves_only_when_there_is_some_and_loads_the_same() {
        let mut data = TerrainData::flat(17, 17, 0.5).unwrap();
        let written = |data: &TerrainData| encode(data).iter().any(|(name, _)| *name == MOWN_FILE);
        assert!(!written(&data));
        let (size_x, _) = data.size();
        let mown = data.mown_mut_in(data.bounds());
        mown[4 * size_x + 3] = 170;
        mown[9 * size_x + 12] = 255;
        assert!(written(&data));
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.mown(), data.mown());
        // A terrain saved before grass could be mown loads with none.
        let older = decode(|name| {
            (name != MOWN_FILE)
                .then(|| files.get(name).cloned())
                .flatten()
        })
        .unwrap();
        assert!(older.mown().is_empty());
    }

    #[test]
    fn painted_water_saves_only_when_there_is_some_and_loads_the_same() {
        let mut data = TerrainData::flat(17, 17, 0.5).unwrap();
        assert!(!encode(&data).iter().any(|(name, _)| *name == WATER_FILE));
        let (size_x, _) = data.size();
        let levels = data.water_mut_in(data.bounds());
        levels[4 * size_x + 3] = 0.0;
        levels[4 * size_x + 4] = 0.625;
        levels[5 * size_x + 4] = 1.0;
        let files = encode(&data);
        assert!(files.iter().any(|(name, _)| *name == WATER_FILE));
        let loaded = decode(|name| {
            files
                .iter()
                .find(|(file, _)| *file == name)
                .map(|(_, bytes)| bytes.clone())
        })
        .unwrap();
        assert_eq!(
            loaded.water_at(3, 4),
            Some(0.0),
            "the bottom is still water"
        );
        let level = loaded.water_at(4, 4).unwrap();
        assert!((level - 0.625).abs() < 1e-4, "{level}");
        assert_eq!(loaded.water_at(4, 5), Some(1.0));
        assert_eq!(loaded.water_at(5, 5), None);
        assert_eq!(loaded.water().iter().filter(|&&l| l != NO_WATER).count(), 3);
    }

    #[test]
    fn holes_save_only_when_there_are_some_and_load_the_same() {
        let mut data = sample_terrain();
        assert!(encode(&data).iter().all(|(name, _)| *name != HOLES_FILE));
        let (size_x, _) = data.size();
        let rect = axcenity_core::SampleRect::new(3, 4, 6, 5);
        let holes = data.holes_mut_in(rect);
        for x in 3..6 {
            holes[4 * size_x + x] = true;
        }
        let files = encode(&data);
        assert!(files.iter().any(|(name, _)| *name == HOLES_FILE));
        let loaded = decode(|name| {
            files
                .iter()
                .find(|(file, _)| *file == name)
                .map(|(_, bytes)| bytes.clone())
        })
        .unwrap();
        assert_eq!(loaded.holes(), data.holes());
        assert!(loaded.is_hole(5, 4) && !loaded.is_hole(6, 4));
    }

    #[test]
    fn missing_paint_is_no_paint_and_missing_heights_are_an_error() {
        let data = sample_terrain();
        let files: HashMap<&str, Vec<u8>> = encode(&data)
            .into_iter()
            .filter(|(name, _)| !name.starts_with("paint"))
            .collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert!(loaded.paint().iter().all(|w| *w == [0; 8]));
        assert_eq!(loaded.foliage().len(), 1);

        let without_foliage: HashMap<&str, Vec<u8>> = encode(&data)
            .into_iter()
            .filter(|(name, _)| *name != FOLIAGE_FILE)
            .collect();
        let loaded = decode(|name| without_foliage.get(name).cloned()).unwrap();
        assert!(loaded.foliage().is_empty());
        let only_manifest = files.get(MANIFEST_FILE).cloned();
        let error = decode(|name| {
            (name == MANIFEST_FILE)
                .then(|| only_manifest.clone())
                .flatten()
        })
        .unwrap_err();
        assert!(error.to_string().contains("heights.png"), "{error}");
    }

    #[test]
    fn foliage_keeps_collide_and_a_model_path() {
        let mut data = TerrainData::flat(9, 9, 0.0).unwrap();
        data.foliage_mut().push(axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Model("assets/models/Bush.glb".into()),
            x: 1.0,
            z: 2.0,
            yaw: 0.0,
            scale: 1.0,
            collide: true,
            shadow: true,
            lean: 0.0,
            sink: 0.0,
        });
        // One that casts no shadow (a ScatterRule's or palette item's
        // `CastShadow` off).
        let shadowless = axcenity_core::FoliageInstance {
            shadow: false,
            ..data.foliage()[0].clone()
        };
        data.foliage_mut().push(shadowless);
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.foliage(), data.foliage());
        assert!(loaded.foliage()[0].collide);
        assert!(loaded.foliage()[0].shadow && !loaded.foliage()[1].shadow);
        // Only the one that casts none says so in the file.
        let written = String::from_utf8(files[FOLIAGE_FILE].clone()).unwrap();
        assert_eq!(written.matches("\"shadow\"").count(), 1, "{written}");

        let text = br#"{
  "instances": [
    { "kind": "prop", "name": "Crate", "x": 0.0, "z": 0.0, "yaw": 0.0, "scale": 1.0 }
  ]
}"#;
        let old = decode_foliage(text, &mut Vec::new()).unwrap();
        assert_eq!(old.len(), 1);
        assert!(!old[0].collide);
        assert!(old[0].shadow);
        assert_eq!((old[0].lean, old[0].sink), (0.0, 0.0));
        assert_eq!(
            old[0].source,
            axcenity_core::FoliageSource::Prop(axcenity_core::FoliageProp::Crate)
        );
    }

    #[test]
    fn foliage_past_the_limit_is_left_out_and_reported() {
        let record =
            r#"{ "kind": "prop", "name": "Crate", "x": 1.0, "z": 1.0, "yaw": 0.0, "scale": 1.0 }"#;
        let written = MAX_FOLIAGE_INSTANCES + 5;
        let text = format!("{{\"instances\": [{}]}}", vec![record; written].join(","));
        let mut notes = Vec::new();
        let kept = decode_foliage(text.as_bytes(), &mut notes).unwrap();
        assert_eq!(kept.len(), MAX_FOLIAGE_INSTANCES);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(
            notes[0].contains(&written.to_string()) && notes[0].contains("the last 5"),
            "{notes:?}"
        );

        // At the limit there is nothing to say.
        let text = format!("{{\"instances\": [{}]}}", [record; 3].join(","));
        let mut notes = Vec::new();
        assert_eq!(
            decode_foliage(text.as_bytes(), &mut notes).unwrap().len(),
            3
        );
        assert!(notes.is_empty());
    }

    #[test]
    fn an_unreadable_foliage_file_loads_the_terrain_bare_and_says_so() {
        let data = TerrainData::flat(9, 9, 0.0).unwrap();
        let mut files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        files.insert(FOLIAGE_FILE, b"{ not json".to_vec());
        let mut notes = Vec::new();
        let loaded = decode_reporting(|name| files.get(name).cloned(), &mut notes).unwrap();
        assert!(loaded.foliage().is_empty());
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains(FOLIAGE_FILE), "{notes:?}");
        // `decode` loads it the same way, quietly.
        assert!(
            decode(|name| files.get(name).cloned())
                .unwrap()
                .foliage()
                .is_empty()
        );
    }

    #[test]
    fn foliage_keeps_lean_and_sink_and_leaves_them_out_when_upright() {
        let mut data = TerrainData::flat(9, 9, 0.0).unwrap();
        let fern = |lean: f32, sink: f32| axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Prop(axcenity_core::FoliageProp::Rock),
            x: 1.0,
            z: 2.0,
            yaw: 0.5,
            scale: 1.2,
            collide: false,
            shadow: true,
            lean,
            sink,
        };
        data.foliage_mut().push(fern(0.6, 0.25));
        data.foliage_mut().push(fern(0.0, 0.0));
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.foliage(), data.foliage());
        // An upright instance is written as before lean and sink existed.
        let text = String::from_utf8(files[FOLIAGE_FILE].clone()).unwrap();
        assert_eq!(text.matches("\"lean\"").count(), 1, "{text}");
        assert_eq!(text.matches("\"sink\"").count(), 1, "{text}");
    }

    #[test]
    fn plants_removed_by_hand_are_saved_and_a_terrain_without_writes_no_file() {
        let mut data = TerrainData::flat(9, 9, 0.0).unwrap();
        assert!(
            encode(&data)
                .iter()
                .all(|(name, _)| *name != REMOVED_PLANTS_FILE)
        );
        let oak = axcenity_core::FoliageInstance {
            source: axcenity_core::FoliageSource::Model("assets/trees/Oak.glb".to_owned()),
            x: 3.25,
            z: 4.5,
            yaw: 0.0,
            scale: 1.0,
            collide: true,
            shadow: true,
            lean: 0.0,
            sink: 0.0,
        };
        assert!(data.remove_generated(&oak));
        // The same spot twice is kept once.
        assert!(!data.remove_generated(&oak));
        let files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        let loaded = decode(|name| files.get(name).cloned()).unwrap();
        assert_eq!(loaded.removed_plants(), data.removed_plants());
        assert!(oak.is_at(&loaded.removed_plants()[0]));
        // A damaged file loads the terrain and says so.
        let mut damaged = files.clone();
        damaged.insert(REMOVED_PLANTS_FILE, b"{".to_vec());
        let mut notes = Vec::new();
        let loaded = decode_reporting(|name| damaged.get(name).cloned(), &mut notes).unwrap();
        assert!(loaded.removed_plants().is_empty());
        assert!(notes[0].contains(REMOVED_PLANTS_FILE), "{notes:?}");
    }

    #[test]
    fn damaged_or_mismatched_files_are_reported() {
        let data = sample_terrain();
        let mut files: HashMap<&str, Vec<u8>> = encode(&data).into_iter().collect();
        files.insert(HEIGHTS_FILE, b"not a png".to_vec());
        let error = decode(|name| files.get(name).cloned()).unwrap_err();
        assert!(error.to_string().contains("heights.png"), "{error}");

        let other = TerrainData::flat(9, 9, 0.0).unwrap();
        files.insert(HEIGHTS_FILE, encode_heights(9, 9, other.heights()));
        let error = decode(|name| files.get(name).cloned()).unwrap_err();
        assert!(error.to_string().contains("says 17 × 9"), "{error}");

        files.insert(
            MANIFEST_FILE,
            br#"{"format_version": 99, "size_x": 9, "size_z": 9}"#.to_vec(),
        );
        assert!(matches!(
            decode(|name| files.get(name).cloned()),
            Err(FileError::TooNew(99))
        ));
    }

    #[test]
    fn an_8_bit_colour_heightmap_reads_its_first_channel() {
        let pixels: Vec<u8> = (0..81).flat_map(|i| [i as u8 * 3, 0, 0]).collect();
        let png = encode_png(9, 9, &pixels, png::ColorType::Rgb, png::BitDepth::Eight);
        let image = decode_image(&png).unwrap();
        assert_eq!(image.values[2], 6.0 / 255.0);
        assert_eq!(&image.rgba8[8..12], &[6, 0, 0, 255]);
        let tiny = encode_png(
            2,
            2,
            &[0; 4],
            png::ColorType::Grayscale,
            png::BitDepth::Eight,
        );
        assert!(decode_image(&tiny).is_err());
    }
}
