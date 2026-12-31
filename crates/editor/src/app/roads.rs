//! Roads, paths and trails in the editor: the Draw Road tool (World ▸
//! Terrain ▸ Road), the presets a TerrainPath can be set up as in one
//! click (Road, Street, Highway, Cobblestone Street, Alley and the rest;
//! its Properties and the tool), and the asphalt and cobblestone materials
//! a road's surface is drawn with.
//!
//! A drawn road is a Spline through the clicked points, a TerrainPath in
//! it set up as the tool's preset, and the ground shaped and painted
//! under it (Apply), all as one undo step. What the road lays on the
//! ground is made by `procedural::roads`, on every device.

use std::path::Path;

use axcenity_core::Vector3;
use axcenity_procedural::paths::Surface;
use axcenity_procedural::wear_decals::WearDecal;
use axcenity_procedural::{PathPreset, PathSettings};
use axcenity_render::glam::Vec3;

use axcenity_locale::{tr, tr_args, tr_key};

use super::*;
use crate::viewport::road::RoadAction;

/// A project's folder and the wear decal looks already in it.
type KnownLooks = (std::path::PathBuf, Vec<(WearDecal, u32)>);

/// The asphalt photographs (`assets/roads/textures/README.md`), by the
/// path they're written to in a project.
pub(in crate::app) const ASPHALT_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/asphalt_color.jpg",
        include_bytes!("../../../../assets/roads/textures/asphalt_color.jpg"),
    ),
    (
        "assets/roads/textures/asphalt_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/asphalt_normal.jpg"),
    ),
    (
        "assets/roads/textures/asphalt_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/asphalt_rough_ao.jpg"),
    ),
];

/// The asphalt's colour, normal and roughness-occlusion files, for the
/// wear decals made from it (`app/wear_decals.rs`).
pub(in crate::app) fn asphalt_map_bytes() -> [&'static [u8]; 3] {
    ASPHALT_MAPS.map(|(_, bytes)| bytes)
}

/// The cobblestone photographs, by the path they're written to in a
/// project.
const COBBLESTONE_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/cobblestone_color.jpg",
        include_bytes!("../../../../assets/roads/textures/cobblestone_color.jpg"),
    ),
    (
        "assets/roads/textures/cobblestone_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/cobblestone_normal.jpg"),
    ),
    (
        "assets/roads/textures/cobblestone_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/cobblestone_rough_ao.jpg"),
    ),
];

/// The asphalt's material file in a project.
pub(crate) const ASPHALT_MATERIAL: &str = "assets/materials/Asphalt.material.json";
/// The cobblestones' material file in a project.
pub(crate) const COBBLESTONE_MATERIAL: &str = "assets/materials/Cobblestone.material.json";

/// A photographed surface's material file: `maps` (colour, normal,
/// roughness-occlusion) repeating every `covers` units on a road's
/// texture coordinates (8 units a copy), turned `rotation` degrees, its
/// repeats hidden.
fn photographed_material(
    maps: &[(&str, &[u8]); 3],
    covers: f32,
    rotation: Option<f32>,
) -> axcenity_assets::MaterialFile {
    use axcenity_assets::{Channel, MapFile, MaterialFile, MaterialMaps};
    let map = |path: &str, channel: Option<Channel>| MapFile {
        path: Some(path.to_owned()),
        channel,
        ..MapFile::default()
    };
    MaterialFile {
        color: Some([1.0, 1.0, 1.0]),
        metalness: Some(0.0),
        roughness: Some(1.0),
        maps: MaterialMaps {
            color: Some(map(maps[0].0, None)),
            normal: Some(map(maps[1].0, None)),
            roughness: Some(map(maps[2].0, Some(Channel::Red))),
            occlusion: Some(map(maps[2].0, Some(Channel::Green))),
            ..MaterialMaps::default()
        },
        tiling: Some([8.0 / covers, 8.0 / covers]),
        rotation,
        hide_repeats: Some(0.6),
        ..MaterialFile::default()
    }
}

/// The asphalt material file: the photograph (fine stones a few
/// millimetres across) covers about 1.2 m (3.4 units).
fn asphalt_material() -> axcenity_assets::MaterialFile {
    photographed_material(&ASPHALT_MAPS, ASPHALT_COVERS, None)
}

/// Units one copy of the asphalt photograph covers.
pub(in crate::app) const ASPHALT_COVERS: f32 = 1.2 / 0.35;

/// The asphalt maps older engines wrote into a project: each one's file,
/// length and FNV-1a hash, so an unchanged copy is replaced by today's.
pub(in crate::app) const OLD_ASPHALT_MAPS: [(&str, usize, u64); 6] = [
    // The smoother Clean Asphalt photo, before 2026-12-24.
    (
        "assets/roads/textures/asphalt_color.jpg",
        311_310,
        0x46b8_d4cc_761f_c9ec,
    ),
    (
        "assets/roads/textures/asphalt_normal.jpg",
        275_596,
        0xcee2_9f40_b286_58b4,
    ),
    (
        "assets/roads/textures/asphalt_rough_ao.jpg",
        244_493,
        0xf0f4_fcdc_4a4c_db82,
    ),
    // Asphalt 015 at its stones' full contrast (its normal map is
    // unchanged since).
    (
        "assets/roads/textures/asphalt_color.jpg",
        478_751,
        0x4a7e_f239_85ef_7403,
    ),
    (
        "assets/roads/textures/asphalt_rough_ao.jpg",
        404_208,
        0x2412_9fbd_895f_4602,
    ),
    // Its pale stones toned down, in the photo's darker grey (its other
    // maps are unchanged since).
    (
        "assets/roads/textures/asphalt_color.jpg",
        457_871,
        0x4492_7859_eca5_e91c,
    ),
];

/// The worn road paint maps older engines wrote into a project, as
/// [`OLD_ASPHALT_MAPS`] are for the asphalt.
pub(in crate::app) const OLD_ROAD_PAINT_MAPS: [(&str, usize, u64); 1] = [
    // Glossier paint (roughness from 0.55), before 2026-12-25: a green
    // lane glared almost white looking into a low sun.
    (
        "assets/roads/textures/road_paint_rough_ao.jpg",
        396_317,
        0x457c_1ac2_4da3_7a75,
    ),
];

/// The cobblestone, sidewalk, curb, paver, bridge stone and concrete and
/// railway ballast maps older engines wrote into a project, as [`OLD_ASPHALT_MAPS`] are for
/// the asphalt.
pub(in crate::app) const OLD_ROAD_SURFACE_MAPS: [(&str, usize, u64); 16] = [
    // Before their once-a-copy patches, bands and drips were evened out,
    // 2026-12-26 (a grid where they tile).
    (
        "assets/roads/textures/ashlar_color.jpg",
        220_777,
        0x4454_2234_6824_f5f1,
    ),
    (
        "assets/roads/textures/ashlar_normal.jpg",
        229_779,
        0x8a5c_fbca_1986_72ed,
    ),
    (
        "assets/roads/textures/ashlar_plain_color.jpg",
        212_466,
        0x6e5a_80c9_bbd1_9321,
    ),
    (
        "assets/roads/textures/ashlar_plain_normal.jpg",
        187_621,
        0xaee6_1de3_d8b3_7fc4,
    ),
    (
        "assets/roads/textures/bridge_concrete_color.jpg",
        261_516,
        0x70af_d694_2e0a_bead,
    ),
    (
        "assets/roads/textures/cobblestone_color.jpg",
        395_554,
        0x78a8_1dec_b3b8_1b03,
    ),
    (
        "assets/roads/textures/cobblestone_normal.jpg",
        286_672,
        0x7372_dc19_626c_5d8d,
    ),
    (
        "assets/roads/textures/cobblestone_rough_ao.jpg",
        191_144,
        0x0932_0ccf_ce4e_8491,
    ),
    (
        "assets/roads/textures/curb_color.jpg",
        147_301,
        0x1c71_acc6_1e0d_2f71,
    ),
    (
        "assets/roads/textures/curb_normal.jpg",
        138_814,
        0xc214_0955_ef1f_7084,
    ),
    (
        "assets/roads/textures/curb_rough_ao.jpg",
        89_061,
        0x77dd_de09_e8ad_a19d,
    ),
    (
        "assets/roads/textures/pavers_color.jpg",
        228_232,
        0x60b5_8fff_ce2b_356c,
    ),
    (
        "assets/roads/textures/sidewalk_color.jpg",
        204_561,
        0x4f7b_0629_f105_6b4d,
    ),
    (
        "assets/roads/textures/sidewalk_normal.jpg",
        232_383,
        0x852a_86dc_30c1_58a5,
    ),
    (
        "assets/roads/textures/sidewalk_rough_ao.jpg",
        149_259,
        0x33ec_b5a4_8d55_e1ad,
    ),
    // The railway ballast before it was drawn grey-brown, 2026-12-30.
    (
        "assets/rail/textures/ballast_color.jpg",
        547_941,
        0x34f3_72cc_98de_4e01,
    ),
];

/// The asphalt's material file as older engines wrote it: the smoother
/// photo every 6 units.
pub(in crate::app) fn old_asphalt_json() -> String {
    axcenity_assets::material_json(&photographed_material(&ASPHALT_MAPS, 6.0, None))
}

pub(in crate::app) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Replaces the asphalt, road paint and railway ballast an older engine
/// wrote into the project in `folder` with today's where it's unchanged
/// (its maps as written, the asphalt's and the ballast's material files as
/// written): a project's own edits are kept. Returns the project paths it replaced (they need
/// reading again).
pub(in crate::app) fn refresh_old_road_maps(folder: &Path) -> Vec<String> {
    let mut replaced = Vec::new();
    refresh_maps(folder, &ASPHALT_MAPS, &OLD_ASPHALT_MAPS, &mut replaced);
    refresh_maps(
        folder,
        &ROAD_PAINT_MAPS,
        &OLD_ROAD_PAINT_MAPS,
        &mut replaced,
    );
    for maps in ROAD_SURFACE_MAPS {
        refresh_maps(folder, maps, &OLD_ROAD_SURFACE_MAPS, &mut replaced);
    }
    let path = folder.join(ASPHALT_MATERIAL);
    if std::fs::read_to_string(&path).is_ok_and(|text| text == old_asphalt_json())
        && std::fs::write(&path, axcenity_assets::material_json(&asphalt_material())).is_ok()
    {
        replaced.push(ASPHALT_MATERIAL.to_owned());
    }
    let path = folder.join(axcenity_procedural::rail::BALLAST_MATERIAL);
    if std::fs::read_to_string(&path).is_ok_and(|text| old_ballast_jsons().contains(&text))
        && std::fs::write(&path, axcenity_assets::material_json(&ballast_material())).is_ok()
    {
        replaced.push(axcenity_procedural::rail::BALLAST_MATERIAL.to_owned());
    }
    replaced
}

/// The road surface sets [`OLD_ROAD_SURFACE_MAPS`] holds old versions of.
pub(in crate::app) static ROAD_SURFACE_MAPS: [&[(&str, &[u8])]; 8] = [
    &COBBLESTONE_MAPS,
    &SIDEWALK_MAPS,
    &CURB_MAPS,
    &PAVER_MAPS,
    &BRIDGE_CONCRETE_MAPS,
    &BRIDGE_STONE_MAPS,
    &BRIDGE_PLAIN_STONE_MAPS,
    &BALLAST_MAPS,
];

/// Writes today's `maps` over each one in the project in `folder` that's
/// byte for byte one of the `old` versions, adding its path to `replaced`.
fn refresh_maps(
    folder: &Path,
    maps: &[(&str, &[u8])],
    old: &[(&str, usize, u64)],
    replaced: &mut Vec<String>,
) {
    for &(file, bytes) in maps {
        let path = folder.join(file);
        let Ok(length) = std::fs::metadata(&path).map(|meta| meta.len()) else {
            continue;
        };
        let mut versions = old
            .iter()
            .filter(|(old, old_length, _)| *old == file && *old_length as u64 == length)
            .peekable();
        if versions.peek().is_none() {
            continue;
        }
        let Ok(read) = std::fs::read(&path) else {
            continue;
        };
        let hash = fnv1a(&read);
        if versions.any(|(_, _, old)| *old == hash) && std::fs::write(&path, bytes).is_ok() {
            replaced.push(file.to_owned());
        }
    }
}

/// The cobblestone material file: the photograph covers 2.4 m (6.9
/// units), turned a quarter so its rows of stones run across the road, as
/// they're laid.
fn cobblestone_material() -> axcenity_assets::MaterialFile {
    photographed_material(&COBBLESTONE_MAPS, 2.4 / 0.35, Some(90.0))
}

/// The broom-finished concrete a sidewalk's slabs are drawn with
/// (`assets/roads/textures/sidewalk.py` makes it), by the path each map
/// is written to in a project.
const SIDEWALK_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/sidewalk_color.jpg",
        include_bytes!("../../../../assets/roads/textures/sidewalk_color.jpg"),
    ),
    (
        "assets/roads/textures/sidewalk_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/sidewalk_normal.jpg"),
    ),
    (
        "assets/roads/textures/sidewalk_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/sidewalk_rough_ao.jpg"),
    ),
];

/// The sidewalk concrete's material file: its maps cover a slab, 1.5 m
/// (4.3 units), each way, the broom's strokes running across the walk.
fn sidewalk_material() -> axcenity_assets::MaterialFile {
    photographed_material(&SIDEWALK_MAPS, 1.5 / 0.35, None)
}

/// The curb's formed concrete (`assets/roads/textures/curb.py` makes it),
/// by the path each map is written to in a project.
const CURB_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/curb_color.jpg",
        include_bytes!("../../../../assets/roads/textures/curb_color.jpg"),
    ),
    (
        "assets/roads/textures/curb_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/curb_normal.jpg"),
    ),
    (
        "assets/roads/textures/curb_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/curb_rough_ao.jpg"),
    ),
];

/// The curb concrete's material file: its maps cover 1.5 m (4.3 units)
/// each way, the float's strokes along the curb.
fn curb_material() -> axcenity_assets::MaterialFile {
    photographed_material(&CURB_MAPS, 1.5 / 0.35, None)
}

/// The brick pavers of a planting strip (`assets/roads/textures/pavers.py`
/// makes them), by the path each map is written to in a project.
const PAVER_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/pavers_color.jpg",
        include_bytes!("../../../../assets/roads/textures/pavers_color.jpg"),
    ),
    (
        "assets/roads/textures/pavers_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/pavers_normal.jpg"),
    ),
    (
        "assets/roads/textures/pavers_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/pavers_rough_ao.jpg"),
    ),
];

/// The brick pavers' material file: its maps cover 1.2 m (3.4 units)
/// each way, six pavers along and twelve courses across. Their joints
/// must line up, so only lighter and darker patches hide its repeats.
fn paver_material() -> axcenity_assets::MaterialFile {
    axcenity_assets::MaterialFile {
        keep_joints_lined_up: Some(true),
        ..photographed_material(&PAVER_MAPS, 1.2 / 0.35, None)
    }
}

/// The worn road paint of bike lane markings
/// (`assets/roads/textures/road_paint.py` makes it), by the path each map
/// is written to in a project.
pub(in crate::app) const ROAD_PAINT_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/road_paint_color.jpg",
        include_bytes!("../../../../assets/roads/textures/road_paint_color.jpg"),
    ),
    (
        "assets/roads/textures/road_paint_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/road_paint_normal.jpg"),
    ),
    (
        "assets/roads/textures/road_paint_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/road_paint_rough_ao.jpg"),
    ),
];

/// The railway ballast photographs (crushed granite), by the path
/// they're written to in a project.
const BALLAST_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/rail/textures/ballast_color.jpg",
        include_bytes!("../../../../assets/rail/textures/ballast_color.jpg"),
    ),
    (
        "assets/rail/textures/ballast_normal.jpg",
        include_bytes!("../../../../assets/rail/textures/ballast_normal.jpg"),
    ),
    (
        "assets/rail/textures/ballast_rough_ao.jpg",
        include_bytes!("../../../../assets/rail/textures/ballast_rough_ao.jpg"),
    ),
];

/// A railway bed's ballast material file: its maps cover 4 m (11.4 units)
/// each way, so its stones are 30 to 60 mm across, as real ballast is,
/// their bumps and the hollows between them deepened, so they read as
/// loose stones and not a flat picture on the bed's sloped sides.
fn ballast_material() -> axcenity_assets::MaterialFile {
    let mut material = ballast_material_2026_12_30();
    // Its copies aren't shuffled, only lighter and darker in patches: a
    // shuffle cross-fades two copies of the photo, and where they're half
    // and half the stones show twice, a smeared band along the bed's sides
    // (seen from 5 m above, 2026-12-30). Stones hide their own repeats.
    material.keep_joints_lined_up = Some(true);
    material
}

/// The ballast's material file as it was written on 2026-12-30 (stones of
/// their real size, its copies shuffled).
fn ballast_material_2026_12_30() -> axcenity_assets::MaterialFile {
    let mut material = photographed_material(&BALLAST_MAPS, BALLAST_COVERS, None);
    if let Some(normal) = material.maps.normal.as_mut() {
        normal.strength = Some(BALLAST_RELIEF.0);
    }
    if let Some(occlusion) = material.maps.occlusion.as_mut() {
        occlusion.strength = Some(BALLAST_RELIEF.1);
    }
    material
}

/// How strongly the ballast's normal and occlusion maps show.
const BALLAST_RELIEF: (f32, f32) = (1.6, 1.4);

/// Units one copy of the ballast photograph covers.
pub(in crate::app) const BALLAST_COVERS: f32 = 4.0 / 0.35;

/// The ballast's material files as older engines wrote them: the photo
/// every 2 m, its stones half their real size; and then its copies
/// shuffled.
pub(in crate::app) fn old_ballast_jsons() -> [String; 2] {
    [
        axcenity_assets::material_json(&photographed_material(&BALLAST_MAPS, 2.0 / 0.35, None)),
        axcenity_assets::material_json(&ballast_material_2026_12_30()),
    ]
}

/// The worn road paint's material file: its maps cover 1.2 m (3.4 units)
/// each way.
fn road_paint_material() -> axcenity_assets::MaterialFile {
    photographed_material(&ROAD_PAINT_MAPS, 1.2 / 0.35, None)
}

/// The street materials a road's pieces can be drawn in, written into a
/// project when they're first used: each one's material file, maps and
/// material.
fn street_materials() -> [Photographed; 4] {
    use axcenity_procedural::bikeways::PAINT_MATERIAL;
    use axcenity_procedural::streetscape::{CURB_MATERIAL, PAVER_MATERIAL, SIDEWALK_MATERIAL};
    [
        (&SIDEWALK_MAPS, SIDEWALK_MATERIAL, sidewalk_material()),
        (&CURB_MAPS, CURB_MATERIAL, curb_material()),
        (&PAVER_MAPS, PAVER_MATERIAL, paver_material()),
        (&ROAD_PAINT_MAPS, PAINT_MATERIAL, road_paint_material()),
    ]
}

/// The terrain's own gravel and earth maps (`assets/terrain/textures`,
/// the files a Gravel or Dirt layer uses, so a project holds one copy):
/// a painted path's strip is laid in them where there's no terrain to
/// paint (`procedural::bare_paths`).
fn ground_maps(name: &str) -> [(&'static str, &'static [u8]); 3] {
    crate::terrain_studio::ground_texture_files(name).map(|file| {
        let bytes = super::terrain::ground_texture_bytes(&file).unwrap_or_default();
        (&*String::leak(file), bytes)
    })
}

static GRAVEL_GROUND_MAPS: std::sync::LazyLock<[(&str, &[u8]); 3]> =
    std::sync::LazyLock::new(|| ground_maps("gravel"));
static DIRT_GROUND_MAPS: std::sync::LazyLock<[(&str, &[u8]); 3]> =
    std::sync::LazyLock::new(|| ground_maps("dirt"));
static PATH_GRAVEL_MAPS: std::sync::LazyLock<[(&str, &[u8]); 3]> =
    std::sync::LazyLock::new(|| ground_maps("path_gravel"));
static PACKED_EARTH_MAPS: std::sync::LazyLock<[(&str, &[u8]); 3]> =
    std::sync::LazyLock::new(|| ground_maps("packed_earth"));
static BARK_MULCH_MAPS: std::sync::LazyLock<[(&str, &[u8]); 3]> =
    std::sync::LazyLock::new(|| ground_maps("bark_mulch"));

/// A ground texture's material file: its maps (height in red, roughness in
/// green, occlusion in blue) cover `covers` units each way, as its terrain
/// layer's do.
fn ground_material(maps: &[(&str, &[u8]); 3], covers: f32) -> axcenity_assets::MaterialFile {
    use axcenity_assets::{Channel, MapFile, MaterialMaps};
    let mut material = photographed_material(maps, covers, None);
    let channel = |channel| MapFile {
        path: Some(maps[2].0.to_owned()),
        channel: Some(channel),
        ..MapFile::default()
    };
    material.maps = MaterialMaps {
        roughness: Some(channel(Channel::Green)),
        occlusion: Some(channel(Channel::Blue)),
        ..material.maps
    };
    material
}

/// The gravel and earth a painted path lays where there's no terrain.
fn ground_materials() -> [Photographed; 5] {
    use crate::terrain_studio::{BARK_MULCH, DIRT, GRAVEL, PACKED_EARTH, PATH_GRAVEL};
    use axcenity_procedural::bare_paths::{
        BARK_MULCH_MATERIAL, DIRT_PATH_MATERIAL, GRAVEL_PATH_MATERIAL, PACKED_EARTH_MATERIAL,
        PATH_GRAVEL_MATERIAL,
    };
    [
        (
            &GRAVEL_GROUND_MAPS,
            GRAVEL_PATH_MATERIAL,
            ground_material(&GRAVEL_GROUND_MAPS, GRAVEL.tile as f32),
        ),
        (
            &DIRT_GROUND_MAPS,
            DIRT_PATH_MATERIAL,
            ground_material(&DIRT_GROUND_MAPS, DIRT.tile as f32),
        ),
        (
            &PATH_GRAVEL_MAPS,
            PATH_GRAVEL_MATERIAL,
            ground_material(&PATH_GRAVEL_MAPS, PATH_GRAVEL.tile as f32),
        ),
        (
            &PACKED_EARTH_MAPS,
            PACKED_EARTH_MATERIAL,
            ground_material(&PACKED_EARTH_MAPS, PACKED_EARTH.tile as f32),
        ),
        (
            &BARK_MULCH_MAPS,
            BARK_MULCH_MATERIAL,
            ground_material(&BARK_MULCH_MAPS, BARK_MULCH.tile as f32),
        ),
    ]
}

/// A photographed surface: its maps (by the path they're written to), its
/// material file's path and the material file.
pub(super) type Photographed = (
    &'static [(&'static str, &'static [u8]); 3],
    &'static str,
    axcenity_assets::MaterialFile,
);

/// The road's material whose file is `file` (a street material, asphalt or
/// cobblestones), if it's one of them.
pub(super) fn built_in(file: &str) -> Option<Photographed> {
    street_materials()
        .into_iter()
        .chain(ground_materials())
        .chain(
            [Surface::Asphalt, Surface::Cobblestone, Surface::Track]
                .into_iter()
                .filter_map(photographed),
        )
        .find(|(_, path, _)| *path == file)
}

/// The material file a road laid in `surface` names, when it's one of
/// the photographed ones (asphalt, cobblestones).
pub(super) fn surface_material(surface: Surface) -> Option<&'static str> {
    photographed(surface).map(|(_, path, _)| path)
}

/// The photographed surface `surface`, if it is one.
fn photographed(surface: Surface) -> Option<Photographed> {
    match surface {
        Surface::Asphalt => Some((&ASPHALT_MAPS, ASPHALT_MATERIAL, asphalt_material())),
        Surface::Cobblestone => Some((
            &COBBLESTONE_MAPS,
            COBBLESTONE_MATERIAL,
            cobblestone_material(),
        )),
        Surface::Track => Some((
            &BALLAST_MAPS,
            axcenity_procedural::rail::BALLAST_MATERIAL,
            ballast_material(),
        )),
        Surface::None | Surface::Concrete | Surface::Planks => None,
    }
}

/// Writes a photographed surface's maps and material file (`material`,
/// at `material_path`) into the project in `folder` where they aren't
/// there (a project's own edit is kept).
pub(super) fn write_photographed(
    folder: &Path,
    maps: &[(&str, &[u8]); 3],
    material_path: &str,
    material: &axcenity_assets::MaterialFile,
) -> std::io::Result<()> {
    for (file, bytes) in maps {
        let path = folder.join(file);
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, bytes)?;
            super::project_materials::wrote(file);
        }
    }
    let path = folder.join(material_path);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, axcenity_assets::material_json(material))?;
        super::project_materials::wrote(material_path);
    }
    Ok(())
}

/// The riprap stones' photographed granite in a project, and the
/// debris generator's map each is copied from: colour, normal, and height,
/// roughness and occlusion packed in red, green and blue.
const RIPRAP_STONE_MAPS: [(&str, &str); 3] = [
    (
        "assets/roads/textures/riprap_granite_color.jpg",
        "assets/debris/textures/granite_color.jpg",
    ),
    (
        "assets/roads/textures/riprap_granite_normal.jpg",
        "assets/debris/textures/granite_normal.jpg",
    ),
    (
        "assets/roads/textures/riprap_granite_height_rough_ao.jpg",
        "assets/debris/textures/granite_height_rough_ao.jpg",
    ),
];

/// The pea gravel under riprap's stones, darkened to the grey-brown of
/// gravel in the stones' shade (the library's is a pale path gravel).
const RIPRAP_BEDDING_TINT: [f32; 3] = [0.6, 0.57, 0.53];

/// Units a copy of the granite photograph covers (1.5 m).
const RIPRAP_STONE_COVERS: f32 = 1.5 / 0.35;

/// A gabion's stones' colour map in a project: the riprap granite's
/// turned grey ([`grey_stone`]).
const GABION_STONE_COLOR: &str = "assets/roads/textures/gabion_stone_color.jpg";

/// `jpeg` (a stone's colour photograph) turned grey: each pixel mostly its
/// own brightness (a little of its colour kept), the whole brought to a
/// mid grey, as quarried gabion stone is. `None` if it isn't a picture.
fn grey_stone(jpeg: &[u8]) -> Option<Vec<u8>> {
    let picture = image::load_from_memory(jpeg).ok()?.to_rgb8();
    let light = |p: &image::Rgb<u8>| {
        0.299 * f32::from(p[0]) + 0.587 * f32::from(p[1]) + 0.114 * f32::from(p[2])
    };
    let count = (picture.width() * picture.height()).max(1) as f32;
    let mean = picture.pixels().map(light).sum::<f32>() / count;
    // A mid grey on average (sRGB 120).
    let scale = 120.0 / mean.max(1.0);
    let mut out = picture.clone();
    for (to, from) in out.pixels_mut().zip(picture.pixels()) {
        let l = light(from);
        for k in 0..3 {
            let c = 0.85 * l + 0.15 * f32::from(from[k]);
            to[k] = (c * scale).round().clamp(0.0, 255.0) as u8;
        }
    }
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92)
        .encode(
            out.as_raw(),
            out.width(),
            out.height(),
            image::ExtendedColorType::Rgb8,
        )
        .ok()?;
    Some(bytes)
}

/// The riprap stones' material file: the granite on the stones' own
/// texture coordinates (8 units a copy, as a road's), its repeats hidden.
/// The shade riprap stone `material` (one of
/// [`axcenity_procedural::structures::RIPRAP_STONE_TONES`]) is drawn in:
/// the grey granite light or mid grey, or the granite's warm brown as
/// photographed (the fewest).
fn riprap_tone(material: &str) -> [f32; 3] {
    use axcenity_procedural::structures::RIPRAP_STONE_TONES;
    match RIPRAP_STONE_TONES.iter().position(|tone| *tone == material) {
        Some(1) => [0.7, 0.71, 0.72],
        Some(2) => [0.95, 0.93, 0.9],
        _ => [0.92, 0.92, 0.93],
    }
}

/// Whether riprap or gabion stone `material` is drawn in the granite
/// turned grey ([`GABION_STONE_COLOR`]): all but riprap's brown stones.
fn grey_granite(material: &str) -> bool {
    use axcenity_procedural::structures::RIPRAP_STONE_TONES;
    material != RIPRAP_STONE_TONES[2]
}

fn riprap_stone_material() -> axcenity_assets::MaterialFile {
    stone_material(RIPRAP_STONE_MAPS[0].0)
}

/// A stone material file in the granite's normal, roughness and
/// occlusion maps, with the colour map `color`.
fn stone_material(color: &str) -> axcenity_assets::MaterialFile {
    use axcenity_assets::{Channel, MapFile, MaterialFile, MaterialMaps};
    let map = |path: &str, channel: Option<Channel>| MapFile {
        path: Some(path.to_owned()),
        channel,
        ..MapFile::default()
    };
    let [_, normal, packed] = RIPRAP_STONE_MAPS.map(|(file, _)| file);
    MaterialFile {
        color: Some([1.0, 1.0, 1.0]),
        metalness: Some(0.0),
        roughness: Some(1.0),
        maps: MaterialMaps {
            color: Some(map(color, None)),
            normal: Some(map(normal, None)),
            roughness: Some(map(packed, Some(Channel::Green))),
            occlusion: Some(map(packed, Some(Channel::Blue))),
            ..MaterialMaps::default()
        },
        tiling: Some([8.0 / RIPRAP_STONE_COVERS, 8.0 / RIPRAP_STONE_COVERS]),
        hide_repeats: Some(0.6),
        ..MaterialFile::default()
    }
}

/// `preset`'s name in the editor's language.
pub(crate) fn preset_label(preset: PathPreset) -> &'static str {
    match preset {
        PathPreset::Road => tr("Road"),
        PathPreset::Street => tr("Street"),
        PathPreset::Highway => tr("Highway"),
        PathPreset::CobblestoneStreet => tr("Cobblestone Street"),
        PathPreset::Alley => tr("Alley"),
        PathPreset::GravelRoad => tr("Gravel Road"),
        PathPreset::DirtRoad => tr("Dirt Road"),
        PathPreset::ConcretePath => tr("Concrete Path"),
        PathPreset::Boardwalk => tr("Boardwalk"),
        PathPreset::Footpath => tr("Footpath"),
        PathPreset::Trail => tr("Trail"),
        PathPreset::Railway => tr("Railway"),
        PathPreset::BranchLine => tr("Branch Line"),
        PathPreset::Siding => tr("Siding"),
        PathPreset::DoubleTrack => tr("Double Track"),
    }
}

/// What `preset` lays, for its button's tip, in English (shown through
/// `tr`).
pub(crate) fn preset_hint(preset: PathPreset) -> &'static str {
    match preset {
        PathPreset::Road => tr_key(
            "A country road: asphalt with a dashed center line, white edge lines and gravel \
             shoulders.",
        ),
        PathPreset::Street => tr_key(
            "A town street: asphalt with a double center line, curbs with gutters and a \
             sidewalk on each side.",
        ),
        PathPreset::Highway => tr_key(
            "A divided highway: two lanes each way either side of a concrete barrier, with \
             edge lines and gravel shoulders.",
        ),
        PathPreset::CobblestoneStreet => tr_key(
            "An old town street of stone setts, with curbs and a sidewalk on each side and no \
             paint.",
        ),
        PathPreset::Alley => {
            tr_key("A narrow concrete lane behind buildings, one car wide, with no markings.")
        }
        PathPreset::GravelRoad => tr_key(
            "An unpaved gravel road wide enough for a car, with no markings: a back road, a \
             drive or an alley.",
        ),
        PathPreset::DirtRoad => tr_key(
            "An unpaved dirt road wide enough for a car, with no markings and worn a little in \
             the middle: a farm track or a lane.",
        ),
        PathPreset::ConcretePath => tr_key("A concrete path, for parks and yards."),
        PathPreset::Boardwalk => {
            tr_key("A walk of wooden boards laid across it, for beaches, marshes and piers.")
        }
        PathPreset::Footpath => tr_key("A gravel footpath painted into the ground."),
        PathPreset::Trail => tr_key(
            "A worn dirt trail that dips in the middle, with plants growing close to its edges.",
        ),
        PathPreset::Railway => tr_key(
            "A main line railway: one track of steel rails on concrete ties, in a bed of \
             crushed stone ballast.",
        ),
        PathPreset::BranchLine => tr_key(
            "A country branch line: one track on wooden ties held by spiked tie plates, in a \
             stone ballast bed.",
        ),
        PathPreset::Siding => {
            tr_key("A little-used siding: rusty rails on old wooden ties, in a stone ballast bed.")
        }
        PathPreset::DoubleTrack => tr_key(
            "Two railway tracks side by side, 4.1 m apart, on concrete ties in one ballast bed.",
        ),
    }
}

/// A bridge's photographed looks (`assets/roads/textures/README.md`):
/// each material file in a project, its maps by the path they're written
/// to, the metres its photo covers, and the shade it's drawn in.
type BridgeLook = (
    &'static str,
    &'static [(&'static str, &'static [u8]); 3],
    f32,
    [f32; 3],
);

/// The bridge concrete's maps, and the weathering steel's.
static BRIDGE_CONCRETE_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/bridge_concrete_color.jpg",
        include_bytes!("../../../../assets/roads/textures/bridge_concrete_color.jpg"),
    ),
    (
        "assets/roads/textures/bridge_concrete_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/bridge_concrete_normal.jpg"),
    ),
    (
        "assets/roads/textures/bridge_concrete_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/bridge_concrete_rough_ao.jpg"),
    ),
];

static WEATHERING_STEEL_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/weathering_steel_color.jpg",
        include_bytes!("../../../../assets/roads/textures/weathering_steel_color.jpg"),
    ),
    (
        "assets/roads/textures/weathering_steel_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/weathering_steel_normal.jpg"),
    ),
    (
        "assets/roads/textures/weathering_steel_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/weathering_steel_rough_ao.jpg"),
    ),
];

/// A stone arch bridge's dressed stone: our own coursed ashlar
/// (`ashlar.py`).
static BRIDGE_STONE_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/ashlar_color.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_color.jpg"),
    ),
    (
        "assets/roads/textures/ashlar_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_normal.jpg"),
    ),
    (
        "assets/roads/textures/ashlar_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_rough_ao.jpg"),
    ),
];

/// The same stone as one dressed face without joints, for an arch's
/// voussoirs, each cut on its own.
static BRIDGE_PLAIN_STONE_MAPS: [(&str, &[u8]); 3] = [
    (
        "assets/roads/textures/ashlar_plain_color.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_plain_color.jpg"),
    ),
    (
        "assets/roads/textures/ashlar_plain_normal.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_plain_normal.jpg"),
    ),
    (
        "assets/roads/textures/ashlar_plain_rough_ao.jpg",
        include_bytes!("../../../../assets/roads/textures/ashlar_plain_rough_ao.jpg"),
    ),
];

static BRIDGE_LOOKS: [BridgeLook; 6] = [
    // Its form panels come out the size of plywood sheets (1.2 m wide),
    // its tie holes about 0.6 m apart.
    (
        axcenity_procedural::structures::BRIDGE_CONCRETE_MATERIAL,
        &BRIDGE_CONCRETE_MAPS,
        4.9,
        [1.0; 3],
    ),
    (
        axcenity_procedural::structures::WEATHERING_STEEL_MATERIAL,
        &WEATHERING_STEEL_MAPS,
        2.2,
        [1.0; 3],
    ),
    // The abutment's precast panels: the concrete a shade darker, and
    // two.
    (
        axcenity_procedural::structures::BRIDGE_PANEL_GREY_MATERIAL,
        &BRIDGE_CONCRETE_MAPS,
        4.9,
        [0.93, 0.925, 0.91],
    ),
    (
        axcenity_procedural::structures::BRIDGE_PANEL_DARK_MATERIAL,
        &BRIDGE_CONCRETE_MAPS,
        4.9,
        [0.86, 0.85, 0.83],
    ),
    // An arch bridge's ashlar: courses about half a metre high, the walls
    // a shade darker than the ring of voussoirs round each opening (each
    // stone cut on its own, so plain dressed faces).
    (
        axcenity_procedural::structures::BRIDGE_STONE_MATERIAL,
        &BRIDGE_STONE_MAPS,
        3.2,
        [0.9, 0.89, 0.87],
    ),
    (
        axcenity_procedural::structures::BRIDGE_RING_STONE_MATERIAL,
        &BRIDGE_PLAIN_STONE_MAPS,
        3.2,
        [1.0; 3],
    ),
];

/// A bridge look's material file: its photo covering `metres` on a
/// structure's texture coordinates
/// ([`TEXTURE_UNITS`](axcenity_procedural::structures::TEXTURE_UNITS) a
/// copy) in `shade`, its repeats hidden.
fn bridge_material(
    maps: &[(&str, &[u8]); 3],
    metres: f32,
    shade: [f32; 3],
) -> axcenity_assets::MaterialFile {
    let units = metres / 0.35;
    let structure = axcenity_procedural::structures::TEXTURE_UNITS as f32;
    // `photographed_material` fits a photo to a road's 8 units a copy.
    axcenity_assets::MaterialFile {
        color: Some(shade),
        // Dressed stone's joints stay lined up: only lighter and darker
        // patches hide its repeats.
        keep_joints_lined_up: std::ptr::eq(maps, &BRIDGE_STONE_MAPS).then_some(true),
        ..photographed_material(maps, units * 8.0 / structure, None)
    }
}

impl EditorApp {
    /// Writes a bridge's photographed concrete and weathering steel
    /// ([`BRIDGE_LOOKS`]) into the project once a road lays a piece drawn
    /// with it, where they aren't there (a project's own edit is kept).
    /// Until then the pieces keep their plain material. Run after the
    /// generators; each looked for on disk once a project.
    pub(super) fn install_used_bridge_looks(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        static DONE: std::sync::Mutex<Vec<(std::path::PathBuf, &str)>> =
            std::sync::Mutex::new(Vec::new());
        let mut done = DONE.lock().unwrap_or_else(|p| p.into_inner());
        let wanted: Vec<&BridgeLook> = BRIDGE_LOOKS
            .iter()
            .filter(|(file, ..)| !done.iter().any(|(p, f)| *p == project && f == file))
            .collect();
        if wanted.is_empty() {
            return;
        }
        let used: Vec<String> = self
            .world
            .all_below(self.world.workspace(), |class| {
                class == ClassName::TerrainPath
            })
            .into_iter()
            .filter_map(|path| self.world.get(path))
            .flat_map(|path| path.children().to_vec())
            .filter_map(|child| self.world.get(child))
            .filter_map(|child| child.property("MaterialVariant").and_then(Value::as_str))
            .map(str::to_owned)
            .collect();
        for (file, maps, metres, shade) in wanted {
            if !used.iter().any(|u| u == file) {
                continue;
            }
            match write_photographed(
                &project,
                maps,
                file,
                &bridge_material(maps, *metres, *shade),
            ) {
                Ok(()) => {
                    // Read again: the pieces asked for it before it was there.
                    self.assets.forget(file);
                    done.push((project.clone(), file));
                }
                Err(err) => {
                    self.output.error(tr_args(
                        "Could not write a bridge's pictures: {err}",
                        &[("err", &err)],
                    ));
                    done.push((project.clone(), file));
                }
            }
        }
    }
}

impl EditorApp {
    /// The material file's path in the open project of the photographed
    /// surface `surface` (asphalt, cobblestones), written there the first
    /// time. `None` without a project (the road is then drawn in the
    /// built-in look: dark concrete, grey stone) or for another surface.
    pub(super) fn surface_variant(&mut self, surface: Surface) -> Option<String> {
        let (maps, path, material) = photographed(surface)?;
        let folder = self.project.as_ref()?.folder.clone();
        match write_photographed(&folder, maps, path, &material) {
            Ok(()) => {
                // Read again, in case it was asked for before it was there.
                self.assets.forget(path);
                Some(path.to_owned())
            }
            Err(error) => {
                self.output.warning(format!(
                    "The road surface's material couldn't be written: {error}."
                ));
                None
            }
        }
    }

    /// Sets the TerrainPath `path` up as `preset` in `world` (no undo step):
    /// its settings, the asphalt material, and the ground layers it paints
    /// added to each terrain that hasn't got them.
    pub(super) fn set_up_path(&mut self, path: InstanceId, preset: PathPreset) {
        for (name, value) in preset.properties() {
            let _ = self.world.set_property(path, name, value);
        }
        let variant = self.surface_variant(preset.surface()).unwrap_or_default();
        let _ = self
            .world
            .set_property(path, "SurfaceMaterialVariant", Value::String(variant));
        self.add_path_layers(preset);
    }

    /// Adds the ground layers `preset` paints (Dirt, Gravel) to every
    /// terrain in the Workspace that hasn't got a layer of that name. They
    /// show only where a path's Apply paints them: the built-in Gravel and
    /// Dirt grow by themselves across the whole terrain (in patches, on
    /// slopes), so a road added them all over it until 2026-12-24.
    pub(super) fn add_path_layers(&mut self, preset: PathPreset) {
        for wanted in preset.layers() {
            self.add_path_layer(wanted);
        }
    }

    /// Adds the built-in ground layer named `wanted` (Gravel, Dirt, Path
    /// Gravel, Packed Earth, Bark Mulch) to every terrain in the Workspace
    /// that hasn't got a layer of that name, painted only. A terrain with
    /// no room left for another layer is said in Output.
    pub(super) fn add_path_layer(&mut self, wanted: &str) {
        let Some(layer_preset) = crate::terrain_studio::path_layer(wanted) else {
            return;
        };
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        let layer_preset = crate::terrain_studio::LayerPreset {
            rule: crate::terrain_studio::LayerRule::None,
            ..layer_preset
        };
        for (terrain, _) in self.terrains() {
            let layers = axcenity_terrain::materials::layers(&self.world, terrain);
            let has = layers.iter().any(|&layer| {
                self.world
                    .get(layer)
                    .is_some_and(|l| l.name().eq_ignore_ascii_case(layer_preset.name))
            });
            if has {
                continue;
            }
            if layers.len() >= axcenity_core::MAX_TERRAIN_LAYERS {
                let name = self
                    .world
                    .get(terrain)
                    .map(|t| t.name().to_owned())
                    .unwrap_or_default();
                self.output.warning(tr_args(
                    "{terrain} has no room for another layer, so the path's {layer} isn't painted on it. Remove a layer it doesn't use in the Terrain Studio.",
                    &[("terrain", &name), ("layer", &layer_preset.name)],
                ));
                continue;
            }
            let height = self
                .world
                .get(terrain)
                .and_then(|t| t.property("Size"))
                .and_then(Value::as_vector3)
                .map_or(128.0, |size| size.y);
            if let Some(layer) = super::terrain::new_layer(
                &mut self.world,
                folder.as_deref(),
                terrain,
                &layer_preset,
                height,
            ) {
                let _ = self.world.set_parent(layer, Some(terrain));
            }
        }
    }

    /// A preset button in a TerrainPath's Properties: sets it up as
    /// `preset`, as one undo step.
    pub(super) fn set_path_preset(&mut self, path: InstanceId, preset: PathPreset) {
        if self.playing() {
            return;
        }
        let Some(name) = self.world.get(path).map(|p| p.name().to_owned()) else {
            return;
        };
        let before = self.world.clone();
        let laid = self.laid_ground(&[path]);
        self.set_up_path(path, preset);
        // Its old kind's ground goes back and the new kind's is laid.
        self.lay_changed_ground(&laid);
        self.history.record_world(
            &mut self.world,
            format!("Make {name} a {}", preset.name()),
            before,
        );
        self.generate_frame();
    }

    /// World ▸ Terrain ▸ Road: turns the Draw Road tool on for `preset`, or
    /// off when it's on for it already.
    pub(super) fn toggle_road_tool(&mut self, preset: PathPreset) {
        if self.road_tool == Some(preset) {
            self.put_road_tool_down(preset);
            return;
        }
        self.viewport.road_tool.stop();
        self.stop_laying();
        self.put_left_button_tools_away();
        self.road_tool = Some(preset);
        self.last_path_kinds[usize::from(preset.rail())] = preset;
        // Another kind than one of the user's own (`app/road_kinds.rs`),
        // keeping the options changed for the last one when asked.
        let was_own = self.road_kind.take().is_some();
        if was_own || self.road_options.kind != preset {
            self.road_options = if self.road_draw.keep_options && !was_own {
                self.road_options.carried_to(preset)
            } else {
                super::road_panel::RoadOptions::of(preset)
            };
        }
        // Its options are at the top of Properties while it's on
        // (`app/tool_panel.rs`); with Properties closed, in its tab.
        if !self.layout.is_open(Pane::Roads) && !self.layout.is_open(Pane::Properties) {
            self.layout.open(Pane::Roads);
        }
        // A railway's words say track, not road.
        let kind = [("kind", &preset_label(preset) as &dyn std::fmt::Display)];
        // One short sentence: it shows in the status bar, where a longer
        // one was cut off; the Roads options and the bar's hint have the
        // rest (raising points, typed lengths, snapping).
        let how = if preset.rail() {
            tr_args(
                "Draw {kind}: click where the track starts, then at each bend; double-click or Enter ends it.",
                &kind,
            )
        } else {
            tr_args(
                "Draw {kind}: click where the road starts, then at each bend; double-click or Enter ends it.",
                &kind,
            )
        };
        self.output.info(how);
    }

    /// The Draw Road tool's button pressed again while it's on: what's
    /// drawn is laid, as Enter does, rather than lost, and the status bar
    /// says what became of the clicks.
    pub(super) fn put_road_tool_down(&mut self, preset: PathPreset) {
        let input = &mut self.viewport.road_tool;
        // Drawing on from a track's end with no click yet holds only that
        // end: nothing of the user's.
        let clicked = input.carry_on.is_none() && !input.points.is_empty();
        let points = std::mem::take(&mut input.points);
        let laid = points.len() >= 2;
        if laid {
            self.lay_more(preset, &points, true);
        }
        self.road_tool = None;
        self.viewport.road_tool.stop();
        self.stop_laying();
        let words = match (laid, preset.rail()) {
            (true, true) => tr("Drawing stopped: the track drawn so far is laid."),
            (true, false) => tr("Drawing stopped: the road drawn so far is laid."),
            (false, true) if clicked => {
                tr("Drawing stopped: a track needs a second click, so nothing was laid.")
            }
            (false, false) if clicked => {
                tr("Drawing stopped: a road needs a second click, so nothing was laid.")
            }
            _ => return,
        };
        self.output.info(words);
    }

    /// What the Draw Road tool did in the viewport.
    pub(super) fn road_action(&mut self, action: RoadAction) {
        // The Draw Hedge tool draws with the road tool's drawing.
        if let Some(look) = self.hedge_tool {
            self.hedge_action(look, action);
            return;
        }
        match action {
            RoadAction::Raise(steps) => self.road_draw.raise_by(steps),
            RoadAction::RaiseTo(units) => self.road_draw.raise_to(units),
            RoadAction::RaiseAtLeast(units) => self.road_draw.raise_at_least(units),
            RoadAction::Stop => {
                self.road_tool = None;
                self.stop_laying();
                self.viewport.road_tool.stop();
            }
            RoadAction::Pick(at) => self.pick_road_kind(at),
            RoadAction::Refused(why) => {
                // In the status bar too, so a click that did nothing
                // always says why.
                let words = axcenity_locale::tr_args(
                    "The next point can't go there. {why}",
                    &[("why", &why.text())],
                );
                self.output.info(words.clone());
                self.toasts.refused(words);
            }
            RoadAction::OnePoint => self.toasts.warning(tr(
                "A road needs at least two points, so that one was let go. Click where the road starts.",
            )),
            RoadAction::Lay(points) => {
                if let Some(preset) = self.road_tool {
                    let laid = self.lay_more(preset, &points, false);
                    // Nothing could be laid and nothing was before: the
                    // points go, so the next click doesn't start from them.
                    if laid.is_none() && self.laying_road.is_none() {
                        self.viewport.road_tool.stop();
                    }
                }
            }
            RoadAction::Finish(points) => {
                if let Some(preset) = self.road_tool {
                    self.lay_more(preset, &points, true);
                }
                self.stop_laying();
                // The Transit panel's step 1 draws one track (or road):
                // finishing it puts the tool down, so step 2 starts as
                // its card says (`app/transit_steps.rs`).
                if self.transit.drawing_track {
                    self.road_tool = None;
                    self.viewport.road_tool.stop();
                }
            }
            RoadAction::Grid(lines) => {
                if let Some(preset) = self.road_tool {
                    self.draw_road_grid(preset, &lines);
                }
            }
            RoadAction::Roundabout(ring) => {
                if let Some(preset) = self.road_tool {
                    self.draw_roundabout(preset, &ring);
                }
            }
        }
    }

    /// A roundabout's ring of `preset` road through `ring` (round to its
    /// first point again), as one undo step: one way, so no centre line,
    /// no crossings of its own, and every road meeting it gives way.
    /// Selects it.
    pub(super) fn draw_roundabout(
        &mut self,
        preset: PathPreset,
        ring: &[Vec3],
    ) -> Option<InstanceId> {
        if self.playing() || ring.len() < 3 {
            return None;
        }
        let before = self.world.clone();
        let (path, spline_name, _) = self.lay_road(preset, ring, true, false)?;
        let none = Value::EnumItem(axcenity_core::EnumItem {
            enum_name: "TerrainPathLine".to_owned(),
            item: "None".to_owned(),
        });
        for (name, value) in [
            ("Roundabout", Value::Bool(true)),
            ("CenterLine", none),
            ("Crosswalks", Value::Bool(false)),
        ] {
            let _ = self.world.set_property(path, name, value);
        }
        self.history.record_world(
            &mut self.world,
            format!("Draw {} Roundabout", preset.name()),
            before,
        );
        self.generate_frame();
        self.select_from_viewport(Some(path));
        self.output.info(tr_args(
            "Drew {name}, a roundabout. Roads you draw to its ring give way to it; drag its \
             points to change it.",
            &[("name", &spline_name)],
        ));
        Some(path)
    }

    /// A road set up as `preset` through `points`: a Spline, its points and
    /// a TerrainPath, with the ground shaped and painted under it, as one
    /// undo step. Selects the road.
    pub(super) fn draw_road(&mut self, preset: PathPreset, points: &[Vec3]) -> Option<InstanceId> {
        if self.playing() || points.len() < 2 {
            return None;
        }
        let before = self.world.clone();
        // A leg too steep for the ground as it was, shaped to fit.
        self.write_leg_shaping(points);
        let (path, spline_name, shaped) = self.lay_road(preset, points, false, true)?;
        self.history
            .record_world(&mut self.world, format!("Draw {}", preset.name()), before);
        self.generate_frame();
        self.select_from_viewport(Some(path));
        let length: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        let length = road_length_text(f64::from(length));
        let template = if shaped {
            tr(
                "Drew {name}, {length}, and shaped the ground under it. Drag its points to \
                 change it, or pick another kind in its Properties.",
            )
        } else {
            tr(
                "Drew {name}, {length}. Drag its points to change it, or pick another kind in \
                 its Properties.",
            )
        };
        self.output.info(axcenity_locale::fill(
            template,
            &[("name", &spline_name), ("length", &length)],
        ));
        Some(path)
    }

    /// Laying as it's drawn: the road being laid now runs through
    /// `points` (each leg its own undo step, "Extend {kind}"), or, when
    /// none is, a new one does ([`Self::draw_road`]). A drawing begun at
    /// the end of a road of the same kind carries that road on, one road
    /// with no junction between ("Road ends" snapping), and once
    /// `finish`ed, one ending at another's end takes that one in too. A
    /// drawing begun anywhere but where the road being laid began is a
    /// road of its own: it never takes another road's place.
    pub(super) fn lay_more(
        &mut self,
        preset: PathPreset,
        points: &[Vec3],
        finish: bool,
    ) -> Option<InstanceId> {
        if self.playing() || points.len() < 2 {
            return None;
        }
        let laying = self
            .laying_road
            .filter(|&path| self.is_road_of_a_spline(path))
            .zip(self.laying_run.clone())
            .filter(|(_, run)| near_from_above(run.from, points[0]));
        let (path, run) = match laying {
            Some(found) => found,
            None => match self.carried_on(preset, points[0], None) {
                Some(found) => found,
                None => {
                    // Ending on a road's end: that road carried on, drawn
                    // the other way.
                    let ends_on = if finish {
                        points
                            .last()
                            .and_then(|&last| self.carried_on(preset, last, None))
                    } else {
                        None
                    };
                    if let Some((path, mut run)) = ends_on {
                        let back: Vec<Vec3> = points.iter().rev().copied().collect();
                        run.from = back[0];
                        return self.carry_on(preset, path, run, &back, false);
                    }
                    let path = self.draw_road(preset, points);
                    self.laying_road = path;
                    self.laying_run = path.map(|_| LayingRun {
                        from: points[0],
                        ..LayingRun::default()
                    });
                    return path;
                }
            },
        };
        self.carry_on(preset, path, run, points, finish)
    }

    /// Lays the drawn `points` on the road `path` laying `run`, in place of
    /// those drawn before; with `finish`, taking in a road of the same kind
    /// whose end the last one is on. One undo step, "Extend {kind}".
    fn carry_on(
        &mut self,
        preset: PathPreset,
        path: InstanceId,
        run: LayingRun,
        points: &[Vec3],
        finish: bool,
    ) -> Option<InstanceId> {
        self.laying_road = Some(path);
        self.laying_run = Some(run.clone());
        let spline = self.world.get(path)?.parent()?;
        // Carrying a road on, the first point drawn is its end, there already.
        let drawn = if run.kept.is_empty() {
            points
        } else {
            &points[1..]
        };
        let old = drawn_points(&self.world, spline, &run);
        let old_at: Vec<Vec3> = old
            .iter()
            .filter_map(|&id| position(&self.world, id))
            .collect();
        let took = if finish {
            points
                .last()
                .and_then(|&last| self.carried_on(preset, last, Some(path)))
        } else {
            None
        };
        // A double-click or Escape after the last leg: nothing new.
        let same = old_at.len() == drawn.len()
            && old_at.iter().zip(drawn).all(|(a, b)| a.distance(*b) < 1e-2);
        if same && took.is_none() {
            return Some(path);
        }
        let before = self.world.clone();
        // A leg too steep for the ground as it was, shaped to fit.
        self.write_leg_shaping(points);
        // Only longer, as each leg makes it: no ground to give back.
        let grows = old_at.len() <= drawn.len()
            && old_at.iter().zip(drawn).all(|(a, b)| a.distance(*b) < 1e-2);
        let laid = (!grows).then(|| self.laid_ground(&[path]));
        for point in old {
            let _ = self.world.destroy(point);
        }
        let made = self.road_points(preset, points, false, true);
        let skip = usize::from(!run.kept.is_empty());
        put_drawn_points(
            &mut self.world,
            spline,
            made.into_iter().skip(skip).collect(),
            run.at_start,
        );
        if let Some((other, other_run)) = took {
            self.take_in(spline, run.at_start, other, &other_run);
        }
        if let Some(laid) = laid {
            self.put_ground_back(&laid);
        }
        if let Some(settings) = self.world.get(path).and_then(PathSettings::of) {
            let name = self
                .world
                .get(spline)
                .map(|s| s.name().to_owned())
                .unwrap_or_default();
            self.apply_path_to_terrains(path, &settings, &name);
        }
        self.history
            .record_world(&mut self.world, format!("Extend {}", preset.name()), before);
        self.generate_frame();
        Some(path)
    }

    /// Moves the points of the road `other` onto `spline`, carrying it on
    /// from its far end (its first point, `at_start`, else its last), the
    /// end of `other` there (`other_run`) left out as `spline`'s own end is
    /// on it; then `other`'s Spline goes. Its ground stays: this road lays
    /// it now.
    pub(super) fn take_in(
        &mut self,
        spline: InstanceId,
        at_start: bool,
        other: InstanceId,
        other_run: &LayingRun,
    ) {
        let Some(other_spline) = self.world.get(other).and_then(|o| o.parent()) else {
            return;
        };
        // What stood on `other` (a railway's Stations, a Train, a stop
        // calling at its own platforms) stands on this road now.
        let path = self.world.get(spline).and_then(|s| {
            s.children().iter().copied().find(|&c| {
                self.world
                    .get(c)
                    .is_some_and(|i| i.class() == ClassName::TerrainPath)
            })
        });
        if let Some(path) = path {
            let workspace = self.world.workspace();
            let standing: Vec<(InstanceId, &str)> = self
                .world
                .all_below(workspace, |c| {
                    matches!(
                        c,
                        ClassName::Station | ClassName::Train | ClassName::TransitStop
                    )
                })
                .into_iter()
                .flat_map(|id| [(id, "Railway"), (id, "Station")])
                .filter(|&(id, name)| {
                    self.world.get(id).and_then(|i| i.property(name))
                        == Some(&Value::Instance(Some(other)))
                })
                .collect();
            for (id, name) in standing {
                let _ = self
                    .world
                    .set_property(id, name, Value::Instance(Some(path)));
            }
        }
        // Outward from where they meet.
        let mut theirs = other_run.kept.clone();
        if !other_run.at_start {
            theirs.reverse();
        }
        let Some((&joint, outward)) = theirs.split_first() else {
            return;
        };
        let _ = self.world.destroy(joint);
        for &point in outward {
            let moved = if at_start {
                self.world.set_parent_at(point, spline, 0)
            } else {
                self.world.set_parent(point, Some(spline))
            };
            if moved.is_ok() {
                let name = tree::unique_name(&self.world, spline, "Point");
                let _ = self.world.set_name(point, name);
            }
        }
        let _ = self.world.destroy(other_spline);
    }

    /// Ends laying a road as it's drawn: the next drawing is a road of its
    /// own, or carries one on.
    pub(super) fn stop_laying(&mut self) {
        self.laying_road = None;
        self.laying_run = None;
    }

    /// Whether `path` is a TerrainPath in a Spline.
    fn is_road_of_a_spline(&self, path: InstanceId) -> bool {
        road_of_a_spline(&self.world, path)
    }

    /// The road a drawing begun (or ended) at `at` carries on: an open
    /// road of `preset`, not `but`, with an end there from above, and how
    /// it's carried on (its points kept, the new ones going before them
    /// where it's its first point).
    pub(super) fn carried_on(
        &self,
        preset: PathPreset,
        at: Vec3,
        but: Option<InstanceId>,
    ) -> Option<(InstanceId, LayingRun)> {
        let world = &self.world;
        world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&path| Some(path) != but && self.is_road_of_a_spline(path))
            .filter(|&path| world.get(path).is_some_and(|p| same_kind(p, preset)))
            .find_map(|path| Some((path, run_at_end(world, path, at)?)))
    }

    /// Two railways drawn apart whose ends meet (from above): each pair
    /// once, the first in the tree first, with where they meet. "Join
    /// into one track" makes each pair one ([`Self::join_track_pair`]), so no
    /// buffer stops stand between them and one Train runs through.
    pub(super) fn meeting_tracks(&self) -> Vec<(InstanceId, InstanceId, Vec3, Vec3)> {
        let world = &self.world;
        let rails: Vec<InstanceId> = world
            .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
            .into_iter()
            .filter(|&p| road_of_a_spline(world, p))
            .filter(|&p| {
                world
                    .get(p)
                    .and_then(PathSettings::of)
                    .is_some_and(|s| s.surface == Surface::Track)
            })
            .collect();
        let ends = |path: InstanceId| -> Vec<Vec3> {
            open_ends(world, path).map_or(Vec::new(), |(_, first, last)| vec![first, last])
        };
        let tracks =
            |path: InstanceId| world.get(path).and_then(PathSettings::of).map(|s| s.tracks);
        let mut out = Vec::new();
        for (k, &a) in rails.iter().enumerate() {
            for &b in &rails[k + 1..] {
                if tracks(a) != tracks(b) {
                    continue;
                }
                let meets = ends(a).into_iter().find_map(|e| {
                    ends(b)
                        .into_iter()
                        .find(|&f| {
                            axcenity_render::glam::Vec2::new(e.x - f.x, e.z - f.z).length()
                                <= MEET_WITHIN
                        })
                        .map(|f| (e, f))
                });
                if let Some((e, f)) = meets {
                    out.push((a, b, e, f));
                }
            }
        }
        out
    }

    /// Makes the railway `other`, whose end at `theirs` meets `path`'s at
    /// `at`, part of `path`: its points carry `path` on and its Spline
    /// goes, so it's one track with `path`'s settings (whatever stood on
    /// `other`, its Stations or a Train, stands on `path`). No undo step of
    /// its own: [`Self::join_track_pair`] makes the one "Join tracks" step.
    pub(super) fn join_into(
        &mut self,
        path: InstanceId,
        other: InstanceId,
        (at, theirs): (Vec3, Vec3),
    ) -> bool {
        let (Some(run), Some(other_run)) = (
            run_at_end(&self.world, path, at),
            run_at_end(&self.world, other, theirs),
        ) else {
            return false;
        };
        let Some(spline) = self.world.get(path).and_then(|p| p.parent()) else {
            return false;
        };
        self.take_in(spline, run.at_start, other, &other_run);
        if let Some(settings) = self.world.get(path).and_then(PathSettings::of) {
            let name = self
                .world
                .get(spline)
                .map(|s| s.name().to_owned())
                .unwrap_or_default();
            self.apply_path_to_terrains(path, &settings, &name);
        }
        true
    }

    /// A grid of `preset` roads, one through each of `streets` (its ring
    /// closed), as one undo step. Selects the first.
    pub(super) fn draw_road_grid(
        &mut self,
        preset: PathPreset,
        streets: &[crate::viewport::road_draw::Street],
    ) -> Vec<InstanceId> {
        if self.playing() {
            return Vec::new();
        }
        let before = self.world.clone();
        let paths: Vec<InstanceId> = streets
            .iter()
            .filter(|street| street.points.len() >= 2)
            .filter_map(|street| {
                // A grid is raised all over, its streets meeting its ring up there.
                self.lay_road(preset, &street.points, street.closed, false)
                    .map(|(path, ..)| path)
            })
            .collect();
        if paths.is_empty() {
            return paths;
        }
        self.history.record_world(
            &mut self.world,
            format!("Draw {} Grid", preset.name()),
            before,
        );
        self.generate_frame();
        self.select_from_viewport(paths.first().copied());
        self.output.info(tr_args(
            "Drew a grid of {count} roads ({kind}). Each is its own road: drag its points, or pick \
             another kind in its Properties.",
            &[
                ("count", &paths.len().to_string()),
                ("kind", &preset_label(preset)),
            ],
        ));
        paths
    }

    /// Lays a road set up as `preset` through `points` (round to the first
    /// again when `closed`), outside the history: its TerrainPath, its
    /// Spline's name and whether the ground under it was shaped.
    pub(super) fn lay_road(
        &mut self,
        preset: PathPreset,
        points: &[Vec3],
        closed: bool,
        ramps: bool,
    ) -> Option<(InstanceId, String, bool)> {
        let workspace = self.world.workspace();
        let spline = self.world.create(ClassName::Spline).ok()?;
        let spline_name = road_name(&self.world, workspace, preset.name());
        let _ = self.world.set_name(spline, spline_name.clone());
        if closed {
            let _ = self.world.set_property(spline, "Closed", Value::Bool(true));
        }
        self.put_road_points(preset, spline, points, closed, ramps);
        let lift = self.road_draw.lift(preset);
        let path = self.world.create(ClassName::TerrainPath).ok()?;
        let _ = self.world.set_name(path, preset.name());
        let _ = self.world.set_parent(path, Some(spline));
        let _ = self.world.set_parent(spline, Some(workspace));
        self.set_up_path(path, preset);
        // The Roads panel's options, where they're this kind's.
        if self.road_options.kind == preset {
            for (name, value) in self.road_options.properties() {
                let _ = self.world.set_property(path, name, value);
            }
            self.finish_road_options(path, preset);
        }
        // What holds it up off the ground: its bridges' or tunnels' kind
        // (any of them, Automatic).
        if lift.is_some() || self.road_draw.elevation == axcenity_core::spline::Elevation::Automatic
        {
            for (name, value) in self.road_draw.structure_properties() {
                let _ = self.world.set_property(path, name, value);
            }
        }
        let shaped = PathSettings::of(self.world.get(path)?)
            .map(|settings| self.apply_path_to_terrains(path, &settings, &spline_name))
            .is_some_and(|applied| applied.samples > 0);
        Some((path, spline_name, shaped))
    }

    /// Puts SplinePoints on `spline` through `points` (round to the first
    /// again when `closed`): off the ground, raised (or lowered) as the
    /// Roads panel says for `preset`, ramping at its ends with `ramps`;
    /// each point off the ground is held up so.
    fn put_road_points(
        &mut self,
        preset: PathPreset,
        spline: InstanceId,
        points: &[Vec3],
        closed: bool,
        ramps: bool,
    ) {
        for (at, elevation) in self.road_points(preset, points, closed, ramps) {
            let id = super::splines::new_point(&mut self.world, spline, at);
            if let Some(elevation) = elevation {
                let _ = self.world.set_property(id, "Elevation", elevation);
            }
            let _ = self.world.set_parent(id, Some(spline));
        }
    }

    /// Where the SplinePoints of a road set up as `preset` through `points`
    /// go (see [`Self::put_road_points`]), and each one's `Elevation` where
    /// it isn't the class's own.
    pub(super) fn road_points(
        &self,
        preset: PathPreset,
        points: &[Vec3],
        closed: bool,
        ramps: bool,
    ) -> Vec<(Vector3, Option<Value>)> {
        let points = match self.road_draw.lift(preset) {
            Some((height, ramp)) => {
                crate::viewport::road_draw::lifted(points, height, ramp.filter(|_| ramps), closed)
            }
            None => points.iter().map(|&p| (p, 0.0)).collect(),
        };
        // Automatic, every point: each is on the ground, raised or
        // lowered as its height over what's under it makes it.
        let elevation = self.road_draw.elevation;
        let automatic = elevation == axcenity_core::spline::Elevation::Automatic;
        points
            .into_iter()
            .map(|(point, share)| {
                let tidy = |v: f32| (v * 1000.0).round() / 1000.0 + 0.0;
                let at = Vector3::new(tidy(point.x), tidy(point.y), tidy(point.z));
                let elevation = (share > 0.0 || automatic).then(|| {
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "RoadElevation".to_owned(),
                        item: elevation.name().to_owned(),
                    })
                });
                (at, elevation)
            })
            .collect()
    }

    /// Writes the riprap stones' granite and its material file
    /// ([`axcenity_procedural::structures::RIPRAP_STONE_MATERIAL`]) and
    /// the bedding's darkened pea gravel
    /// ([`axcenity_procedural::structures::RIPRAP_BEDDING_MATERIAL`]) into
    /// the project once a road lays riprap, and the gabions' grey granite
    /// ([`axcenity_procedural::structures::GABION_STONE_MATERIAL`]) once
    /// one lays gabions, where they aren't there (a project's own edit is
    /// kept). Until then the stones are plain grey and the bedding dark.
    /// Run after the generators; looked for on disk once a project.
    pub(super) fn install_used_riprap(&mut self) {
        use axcenity_procedural::structures::{GABION_STONE_MATERIAL, RIPRAP_STONE_TONES};
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        // Each material once a project.
        static DONE: std::sync::Mutex<Vec<(std::path::PathBuf, &str)>> =
            std::sync::Mutex::new(Vec::new());
        let mut done = DONE.lock().unwrap_or_else(|p| p.into_inner());
        for material in RIPRAP_STONE_TONES
            .into_iter()
            .chain([GABION_STONE_MATERIAL])
        {
            if done.iter().any(|(p, m)| *p == project && *m == material) {
                continue;
            }
            if self.install_stone(&project, material) {
                done.push((project.clone(), material));
            }
        }
    }

    /// Writes riprap's bedding, the architecture library's pea gravel
    /// darkened ([`axcenity_procedural::structures::RIPRAP_BEDDING_MATERIAL`]),
    /// into `project` where it isn't there. Whether it's there now.
    fn install_riprap_bedding(&mut self, project: &Path) -> bool {
        use axcenity_procedural::structures::RIPRAP_BEDDING_MATERIAL;
        let Some(gravel) = super::architectural_materials::entry("pea_gravel") else {
            return true;
        };
        let bedding = super::built_in_materials::BuiltInMaterial {
            material_file: RIPRAP_BEDDING_MATERIAL.to_owned(),
            tint: RIPRAP_BEDDING_TINT,
            ..gravel.built_in()
        };
        let mut file = bedding.file();
        file.tiling = Some([gravel.tiling(); 2]);
        match super::built_in_materials::install_as(project, &bedding, &file) {
            Ok(wrote) => {
                if wrote {
                    for path in bedding.paths() {
                        self.assets.forget(path);
                    }
                }
                true
            }
            Err(err) => {
                self.output.error(tr_args(
                    "Could not write the riprap's stone pictures: {err}",
                    &[("err", &err)],
                ));
                false
            }
        }
    }

    /// Writes stone `material` (riprap's, or a gabion's) and its maps into
    /// `project` if a road's pieces use it. Whether it's there now.
    fn install_stone(&mut self, project: &Path, material: &'static str) -> bool {
        use axcenity_procedural::structures::GABION_STONE_MATERIAL;
        let laid = self
            .world
            .all_below(self.world.workspace(), |class| {
                class == ClassName::TerrainPath
            })
            .into_iter()
            .filter_map(|path| self.world.get(path))
            .flat_map(|path| path.children().to_vec())
            .filter_map(|child| self.world.get(child))
            .any(|child| {
                child.property("MaterialVariant").and_then(Value::as_str) == Some(material)
            });
        if !laid {
            return false;
        }
        if material == axcenity_procedural::structures::RIPRAP_STONE_MATERIAL
            && !self.install_riprap_bedding(project)
        {
            return false;
        }
        let mut maps: Vec<(&str, std::borrow::Cow<[u8]>)> = Vec::new();
        for (file, source) in RIPRAP_STONE_MAPS {
            match super::debris::photo_bytes(source) {
                Some(bytes) => maps.push((file, bytes.into())),
                None => return false,
            }
        }
        let gabion = material == GABION_STONE_MATERIAL;
        let grey = grey_granite(material);
        if grey {
            let Some(grey) = grey_stone(&maps[0].1) else {
                return false;
            };
            maps[0] = (GABION_STONE_COLOR, grey.into());
        }
        let maps: Vec<(&str, &[u8])> = maps.iter().map(|(f, b)| (*f, b.as_ref())).collect();
        let Ok(maps) = <[(&str, &[u8]); 3]>::try_from(maps) else {
            return false;
        };
        let file = if gabion {
            stone_material(GABION_STONE_COLOR)
        } else {
            let photo = if grey {
                stone_material(GABION_STONE_COLOR)
            } else {
                riprap_stone_material()
            };
            axcenity_assets::MaterialFile {
                color: Some(riprap_tone(material)),
                ..photo
            }
        };
        match write_photographed(project, &maps, material, &file) {
            Ok(()) => {
                // Read again: the stones asked for it before it was there.
                self.assets.forget(material);
                true
            }
            Err(err) => {
                self.output.error(tr_args(
                    "Could not write the riprap's stone pictures: {err}",
                    &[("err", &err)],
                ));
                false
            }
        }
    }

    /// Writes into the project the recipe and model of each kind and look
    /// of street tree a road's planting strip stands (`StreetTree`,
    /// `strip_furniture::LOOKS`), the first time one is used and it isn't
    /// there (a recipe edited in the Tree Studio
    /// is kept, and its model grown again when it's newer). Run after the
    /// generators, so the trees are drawn as soon as they're written.
    pub(super) fn install_used_street_trees(&mut self) {
        use axcenity_procedural::strip_furniture::{LOOKS, StreetTree};
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        // The kinds and looks already looked for in a project, so each is
        // looked for once.
        type Known = Vec<(StreetTree, u64)>;
        static THERE: std::sync::Mutex<Option<(std::path::PathBuf, Known)>> =
            std::sync::Mutex::new(None);
        let mut there = THERE.lock().unwrap_or_else(|p| p.into_inner());
        if there.as_ref().is_none_or(|(folder, _)| *folder != project) {
            *there = Some((project.clone(), Vec::new()));
        }
        let Some((_, known)) = there.as_mut() else {
            return;
        };
        if known.len() as u64 == StreetTree::ALL.len() as u64 * LOOKS {
            return;
        }
        let mut used = Vec::new();
        for path in self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        }) {
            let Some(path) = self.world.get(path) else {
                continue;
            };
            for &child in path.children() {
                let mesh = self
                    .world
                    .get(child)
                    .and_then(|part| part.property("MeshId"))
                    .and_then(Value::as_str);
                if let Some(look) = mesh.and_then(StreetTree::of_mesh_id)
                    && !known.contains(&look)
                    && !used.contains(&look)
                {
                    used.push(look);
                }
            }
        }
        for (kind, look) in used {
            // Not tried again, whether it's written or not.
            known.push((kind, look));
            let stem = kind.look_stem(look);
            match super::trees::tree_files_named(&project, &stem, || kind.look_recipe(look)) {
                Ok(files) => self.assets.forget(&files.mesh_id),
                Err(error) => self.output.warning(format!(
                    "The street trees' model {} couldn't be written: {error}.",
                    kind.look_mesh_id(look)
                )),
            }
        }
    }

    /// Writes into the project the pictures of the wear decals roads have
    /// laid (`Wear` above 0) that aren't there yet: each road uses a few
    /// looks of each kind (`wear_decals::LOOKS_A_ROAD`), made once and
    /// kept. Run after the generators, so a decal's pictures are there
    /// before it's first drawn.
    pub(super) fn install_used_road_wear(&mut self) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        // Looks already there, by project, so each is looked for on disk
        // once rather than every frame.
        static THERE: std::sync::Mutex<Option<KnownLooks>> = std::sync::Mutex::new(None);
        let mut there = THERE.lock().unwrap_or_else(|p| p.into_inner());
        if there.as_ref().is_none_or(|(folder, _)| *folder != project) {
            *there = Some((project.clone(), Vec::new()));
        }
        let Some((_, known)) = there.as_mut() else {
            return;
        };
        let mut looks = Vec::new();
        for path in self.world.all_below(self.world.workspace(), |class| {
            class == ClassName::TerrainPath
        }) {
            let Some(instance) = self.world.get(path) else {
                continue;
            };
            for &child in instance.children() {
                let Some(decal) = self.world.get(child) else {
                    continue;
                };
                if decal.class() != ClassName::ProjectedDecal || decal.name() != "Wear" {
                    continue;
                }
                let Some(texture) = decal.property("Texture").and_then(Value::as_str) else {
                    continue;
                };
                let Some(look) = WearDecal::from_picture(texture) else {
                    continue;
                };
                if known.contains(&look) || looks.contains(&look) {
                    continue;
                }
                // Its mesh too: a look written before patches had one
                // (2026-12-24) is written again, for the road's RaisedPatch.
                let files = look.0.files(look.1);
                let there = files
                    .all()
                    .into_iter()
                    .chain(files.bank.as_deref())
                    .all(|file| project.join(file).is_file());
                if there {
                    known.push(look);
                } else {
                    looks.push(look);
                }
            }
        }
        if looks.is_empty() {
            return;
        }
        match super::wear_decals::write_wear_decal_looks(&project, &looks) {
            Ok(()) => known.extend(looks),
            Err(err) => self.output.error(tr_args(
                "Could not write the road's wear pictures: {err}",
                &[("err", &err)],
            )),
        }
    }
}

/// A road being laid as it's drawn: where its drawing began, and, when it
/// carries on an existing road from one of that road's ends, that road's
/// own points (kept as they are) and whether it carries on from its first
/// point (the new ones then going before them, outward).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct LayingRun {
    pub(super) from: Vec3,
    pub(super) kept: Vec<InstanceId>,
    pub(super) at_start: bool,
}

/// How near (units, from above) a drawn point must be to a road's end to
/// carry that road on: the Road ends snap puts it right on it.
const CARRY_ON_WITHIN: f32 = 0.25;
/// How near (units, from above) two railways' ends must be to count as
/// meeting, for "Join into one track": a metre, as a line's route joins
/// them.
const MEET_WITHIN: f32 = 1.0 / 0.35;

fn near_from_above(a: Vec3, b: Vec3) -> bool {
    axcenity_render::glam::Vec2::new(a.x - b.x, a.z - b.z).length() <= CARRY_ON_WITHIN
}

fn position(world: &World, point: InstanceId) -> Option<Vec3> {
    let at = world.get(point)?.property("Position")?.as_vector3()?;
    Some(Vec3::new(at.x, at.y, at.z))
}

/// The points of `spline` drawn while laying `run`, in the order drawn.
pub(super) fn drawn_points(world: &World, spline: InstanceId, run: &LayingRun) -> Vec<InstanceId> {
    let mut drawn: Vec<InstanceId> = crate::splines::points(world, spline)
        .into_iter()
        .filter(|id| !run.kept.contains(id))
        .collect();
    if run.at_start {
        drawn.reverse();
    }
    drawn
}

/// Puts `points` (as [`EditorApp::road_points`] gives them, in the order
/// drawn) on `spline`: after its other points, or before them, each new
/// one outermost, `at_start`.
pub(super) fn put_drawn_points(
    world: &mut World,
    spline: InstanceId,
    points: Vec<(Vector3, Option<Value>)>,
    at_start: bool,
) {
    for (at, elevation) in points {
        let id = super::splines::new_point(world, spline, at);
        if let Some(elevation) = elevation {
            let _ = world.set_property(id, "Elevation", elevation);
        }
        let _ = if at_start {
            world.set_parent_at(id, spline, 0)
        } else {
            world.set_parent(id, Some(spline))
        };
    }
}

/// Whether a drawing with `preset` carries the road `path` on: one set up
/// as that preset, or a railway of as many tracks. A railway's own
/// settings (its line speed, laid for its line's trains, its ties or
/// rust) are its own: drawing more of it keeps them, as one track (found
/// by Paul, 2026-12-29: the Transit panel lays track at the line's speed,
/// so drawing on from its end made a second track, buffer stops back to
/// back).
pub(super) fn same_kind(path: &axcenity_core::Instance, preset: PathPreset) -> bool {
    if PathPreset::of(path) == Some(preset) {
        return true;
    }
    let Some(settings) = PathSettings::of(path) else {
        return false;
    };
    let wanted = preset.properties();
    let tracks = wanted
        .iter()
        .find(|(name, _)| *name == "Tracks")
        .and_then(|(_, v)| v.as_number());
    preset.surface() == Surface::Track
        && settings.surface == Surface::Track
        && tracks.is_some_and(|t| t.round() as u32 == settings.tracks)
}

pub(super) fn road_of_a_spline(world: &World, path: InstanceId) -> bool {
    world.get(path).is_some_and(|p| {
        p.class() == ClassName::TerrainPath
            && p.parent().is_some_and(|spline| {
                world
                    .get(spline)
                    .is_some_and(|s| s.class() == ClassName::Spline)
            })
    })
}

/// The open road `path`'s Spline points and where its first and last are,
/// if it has two or more and isn't a ring.
pub(super) fn open_ends(world: &World, path: InstanceId) -> Option<(Vec<InstanceId>, Vec3, Vec3)> {
    let spline = world.get(path)?.parent()?;
    if world.get(spline)?.property("Closed") == Some(&Value::Bool(true)) {
        return None;
    }
    let kept = crate::splines::points(world, spline);
    if kept.len() < 2 {
        return None;
    }
    let first = position(world, kept[0])?;
    let last = position(world, *kept.last()?)?;
    Some((kept, first, last))
}

/// How the open road `path` is carried on from its end at `at` (from
/// above), if it has one there.
pub(super) fn run_at_end(world: &World, path: InstanceId, at: Vec3) -> Option<LayingRun> {
    let (kept, first, last) = open_ends(world, path)?;
    let at_start = if near_from_above(last, at) {
        false
    } else if near_from_above(first, at) {
        true
    } else {
        return None;
    };
    Some(LayingRun {
        from: at,
        kept,
        at_start,
    })
}

/// The open ends of the roads (not `laying`) that a road of `preset`
/// drawn from or to them carries on ([`EditorApp::carried_on`]).
pub(super) fn carry_on_ends(
    world: &World,
    preset: PathPreset,
    laying: Option<InstanceId>,
) -> Vec<Vec3> {
    world
        .all_below(world.workspace(), |class| class == ClassName::TerrainPath)
        .into_iter()
        .filter(|&path| Some(path) != laying && road_of_a_spline(world, path))
        .filter(|&path| world.get(path).is_some_and(|p| same_kind(p, preset)))
        .filter_map(|path| open_ends(world, path))
        .flat_map(|(_, first, last)| [first, last])
        .collect()
}

/// Where the open road `path` was drawn to, and the way it was going
/// there (flat, from its last point but one).
pub(super) fn drawn_on_from(world: &World, path: InstanceId) -> Option<(Vec3, Vec3)> {
    let (kept, _, last) = open_ends(world, path)?;
    let before = position(world, kept[kept.len() - 2])?;
    let way = Vec3::new(last.x - before.x, 0.0, last.z - before.z).normalize_or_zero();
    Some((last, way))
}

/// How far apart (units, from above) a railway's end may lie from
/// another's for "Join these two tracks": 40 m, as far as Join the tracks
/// in the Transit panel reaches.
pub(crate) const JOIN_REACH: f32 = 40.0 / 0.35;

/// How nearly (the cosine) a gap between two railways' ends must run
/// along both, so a track beside another isn't offered as a join.
const JOIN_ALONG: f32 = 0.8;

/// Two railways whose ends lie close, to make one track: `path`'s end
/// `point` at `at`, and `other`'s end at `theirs`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TrackJoin {
    pub path: InstanceId,
    pub point: InstanceId,
    pub at: Vec3,
    pub other: InstanceId,
    pub theirs: Vec3,
}

impl TrackJoin {
    /// Whether it joins railways (else roads), for its words.
    pub(crate) fn railway(&self, world: &World) -> bool {
        is_railway(world, self.path)
    }

    /// The middle of the gap, where its button stands.
    pub(crate) fn middle(&self) -> Vec3 {
        (self.at + self.theirs) * 0.5
    }

    /// The gap in metres, from above.
    pub(crate) fn metres(&self) -> f32 {
        axcenity_render::glam::Vec2::new(self.at.x - self.theirs.x, self.at.z - self.theirs.z)
            .length()
            * 0.35
    }

    /// Whether the two ends touch (under a metre apart).
    pub(crate) fn touching(&self) -> bool {
        self.metres() < 1.0
    }

    /// The names of the two tracks (their Splines, as the Explorer shows
    /// them): the selected one's, then the other's.
    pub(crate) fn names(&self, world: &World) -> (String, String) {
        let name = |path: InstanceId| {
            world
                .get(path)
                .and_then(|p| p.parent())
                .and_then(|s| world.get(s))
                .map_or_else(String::new, |s| s.name().to_owned())
        };
        (name(self.path), name(self.other))
    }
}

/// Whether `path` is a railway drawn with a Spline.
fn is_railway(world: &World, path: InstanceId) -> bool {
    road_of_a_spline(world, path)
        && world
            .get(path)
            .and_then(PathSettings::of)
            .is_some_and(|s| s.surface == Surface::Track)
}

/// The road or railway drawn with a Spline that `id` is, or is part of:
/// it, its Spline, or one of its points.
pub(crate) fn road_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    let path = match instance.class() {
        ClassName::TerrainPath => id,
        ClassName::Spline => *instance.children().iter().find(|&&c| {
            world
                .get(c)
                .is_some_and(|c| c.class() == ClassName::TerrainPath)
        })?,
        ClassName::SplinePoint => return road_of(world, instance.parent()?),
        _ => return None,
    };
    road_of_a_spline(world, path).then_some(path)
}

/// Whether the roads `a` and `b` can be made one: railways of as many
/// tracks, or roads of one kind (one width and surface, for roads set
/// up by hand). Joined, the one road takes the first's settings, so two
/// kinds meeting stay two roads, meeting at a junction.
pub(crate) fn joinable(world: &World, a: InstanceId, b: InstanceId) -> bool {
    let (Some(ia), Some(ib)) = (world.get(a), world.get(b)) else {
        return false;
    };
    let (Some(sa), Some(sb)) = (PathSettings::of(ia), PathSettings::of(ib)) else {
        return false;
    };
    if sa.surface == Surface::Track || sb.surface == Surface::Track {
        return sa.surface == sb.surface && sa.tracks == sb.tracks;
    }
    match (PathPreset::of(ia), PathPreset::of(ib)) {
        (Some(x), Some(y)) => x == y,
        _ => sa.surface == sb.surface && (sa.width - sb.width).abs() < 0.01,
    }
}

/// The railway `id` is, or is part of: a railway, its Spline, or one of
/// its points.
pub(crate) fn railway_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    let path = match instance.class() {
        ClassName::TerrainPath => id,
        ClassName::Spline => *instance.children().iter().find(|&&c| {
            world
                .get(c)
                .is_some_and(|c| c.class() == ClassName::TerrainPath)
        })?,
        ClassName::SplinePoint => return railway_of(world, instance.parent()?),
        _ => return None,
    };
    is_railway(world, path).then_some(path)
}

/// Each open end of the railway `path`: its Spline point, where it is
/// and the way the track goes out there (flat).
fn ends_out(world: &World, path: InstanceId) -> Vec<(InstanceId, Vec3, Vec3)> {
    let Some((kept, first, last)) = open_ends(world, path) else {
        return Vec::new();
    };
    let way = |end: Vec3, next: InstanceId| {
        position(world, next).map(|p| Vec3::new(end.x - p.x, 0.0, end.z - p.z).normalize_or_zero())
    };
    let n = kept.len();
    let mut out = Vec::new();
    if let Some(w) = way(first, kept[1]) {
        out.push((kept[0], first, w));
    }
    if let Some(w) = way(last, kept[n - 2]) {
        out.push((kept[n - 1], last, w));
    }
    out
}

/// The nearest end of another road ([`joinable`]: a railway of as many
/// tracks, a road of its kind) to one of the road `path`'s ends that
/// makes one road with it: meeting it, or within [`JOIN_REACH`] straight
/// on from it with that road coming toward it (so not a road laid beside
/// it).
pub(crate) fn track_join_for(world: &World, path: InstanceId) -> Option<TrackJoin> {
    let mine = ends_out(world, path);
    let mut best: Option<(f32, TrackJoin)> = None;
    for other in world.all_below(world.workspace(), |class| class == ClassName::TerrainPath) {
        if other == path || !road_of_a_spline(world, other) || !joinable(world, path, other) {
            continue;
        }
        for &(point, at, out) in &mine {
            for (_, theirs, their_out) in ends_out(world, other) {
                let gap = Vec3::new(theirs.x - at.x, 0.0, theirs.z - at.z);
                let long = gap.length();
                let joins = long <= MEET_WITHIN
                    || (long <= JOIN_REACH
                        && out.dot(gap) >= JOIN_ALONG * long
                        && their_out.dot(-gap) >= JOIN_ALONG * long);
                if joins && best.is_none_or(|(d, _)| long < d) {
                    best = Some((
                        long,
                        TrackJoin {
                            path,
                            point,
                            at,
                            other,
                            theirs,
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, join)| join)
}

impl EditorApp {
    /// "Join these two tracks" (or roads) for the road selected (or its
    /// Spline or a point of it), when one of its ends lies close to
    /// another's. Not while one of its points is dragged: letting go on
    /// another's end joins them then.
    pub(in crate::app) fn track_join_offer(&self) -> Option<TrackJoin> {
        if self.playing() || self.road_tool.is_some() || self.road_drag.is_some() {
            return None;
        }
        let path = road_of(&self.world, self.selected?)?;
        track_join_for(&self.world, path)
    }

    /// Makes the two railways of `join` one track: `path`'s end moved
    /// onto `other`'s (where they don't meet already), then `other` taken
    /// in, its Stations and Trains standing on `path` (`take_in`). One
    /// undo step, "Join tracks"; the track stays selected.
    pub(in crate::app) fn join_track_pair(&mut self, join: TrackJoin) -> bool {
        let before = self.world.clone();
        let to = Vector3::new(join.theirs.x, join.theirs.y, join.theirs.z);
        if join.at.distance(join.theirs) > 0.01
            && self
                .world
                .set_property(join.point, "Position", Value::Vector3(to))
                .is_err()
        {
            return false;
        }
        if !self.join_into(join.path, join.other, (join.theirs, join.theirs)) {
            self.world = before;
            return false;
        }
        let railway = is_railway(&self.world, join.path);
        let step = if railway {
            tr("Join tracks")
        } else {
            tr("Join roads")
        };
        self.history
            .record_world(&mut self.world, step.to_owned(), before);
        self.selected = Some(join.path);
        self.selection = vec![join.path];
        self.toasts.success(if railway {
            tr("Joined into one track")
        } else {
            tr("Joined into one road")
        });
        self.generate_frame();
        true
    }
}

/// A new road's name: `wanted` if no road in `parent` has it, else with
/// the first free number from 2 after a space ("Double Track 2"), which
/// reads better than "Double Track2" for a name of words.
fn road_name(world: &World, parent: InstanceId, wanted: &str) -> String {
    if !wanted.contains(' ') {
        return tree::unique_name(world, parent, wanted);
    }
    std::iter::once(wanted.to_owned())
        .chain((2u64..).map(|n| format!("{wanted} {n}")))
        .find(|name| world.find_first_child(parent, name).is_none())
        .expect("some number is always free")
}

/// A drawn road's length (`units`) for the Console: in the unit chosen in
/// Settings > Units, and in whole metres while that is world units, as the
/// Transit panel says how long a track is (a bare "180" next to its "63 m"
/// was two lengths for one track).
fn road_length_text(units: f64) -> String {
    use axcenity_core::units::{LengthUnit, UNITS_PER_METRE};
    match axcenity_editor_kit::lengths::shown() {
        LengthUnit::Units => axcenity_locale::tr_args(
            "{metres} m",
            &[("metres", &(units / UNITS_PER_METRE).round())],
        ),
        _ => axcenity_editor_kit::lengths::text(units),
    }
}
