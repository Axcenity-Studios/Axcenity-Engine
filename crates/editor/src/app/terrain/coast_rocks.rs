//! The Coast tool's rock blocks on a cliff (`terrain::coast_rocks`): its
//! face, its wet band and its rubble as flat-faced solids
//! (`procedural::cliff_face`), a model a stretch of it in a Model named
//! [`CLIFF_ROCKS`], all one stone (the terrain's rock texture), and the
//! soil laid over the top blocks.

use std::path::Path;

use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::cliff_face::{self, FaceModel};
use axcenity_procedural::cliff_stone;
use axcenity_terrain::coast::{Coast, CoastPlan, Kept, distance_beside};
use axcenity_terrain::coast_plants::{self, LipKind, LipPlant};
use axcenity_terrain::coast_rocks::{self, STONES};

use super::*;
use crate::app::debris::DEBRIS_FOLDER;

/// The Model a cliff's rocks stand in.
pub(in crate::app) const CLIFF_ROCKS: &str = "Cliff Rocks";
/// A [`CLIFF_ROCKS`] model's attributes: the line of the cliff it stands
/// on (world X and Z, `x z` pairs between `;`) and how far either side of
/// it its land reaches, so a coast shaped beside it leaves that land be.
const LINE_ATTRIBUTE: &str = "CliffLine";
const REACH_ATTRIBUTE: &str = "CliffReach";

/// A cliff plant's model (a built-in ground plant, `assets/plants/`) and
/// its bounds (units, at scale 1).
fn lip_model(kind: LipKind) -> (&'static str, Vec3, Vec3) {
    match kind {
        LipKind::Grass => (
            "assets/plants/MeadowGrass.glb",
            Vec3::new(-0.33, -0.03, -0.33),
            Vec3::new(0.23, 0.56, 0.38),
        ),
        LipKind::Sedge => (
            "assets/plants/SedgeTuft.glb",
            Vec3::new(-0.95, -0.03, -0.82),
            Vec3::new(1.0, 1.55, 0.93),
        ),
        LipKind::Shrub => (
            "assets/plants/DuneScrub.glb",
            Vec3::new(-0.72, -0.02, -0.57),
            Vec3::new(0.74, 0.82, 0.64),
        ),
    }
}

/// `plant`'s part box: its middle (world) and size.
fn lip_box(plant: &LipPlant) -> (Vec3, Vec3) {
    let (_, min, max) = lip_model(plant.kind);
    let turn = axcenity_render::glam::Quat::from_euler(
        axcenity_render::glam::EulerRot::YXZ,
        plant.yaw.to_radians(),
        (-plant.lean).to_radians(),
        0.0,
    );
    let middle = (min + max) * 0.5 * plant.scale;
    (plant.foot + turn * middle, (max - min) * plant.scale)
}

/// The stone's maps, written beside the models
/// (`procedural::cliff_stone`): slabs and near-vertical fractures, with
/// the grain of the terrain's rock photograph
/// (`assets/terrain/textures/rock_color.jpg`), so the blocks are the same
/// stone as the rock painted on the terrain round them. Named for the
/// maps' version: a project keeps older blocks' maps.
fn stone_maps() -> [String; 3] {
    let v = cliff_stone::STONE_VERSION;
    ["color", "normal", "orm"].map(|map| format!("CliffStone{v}_{map}.jpg"))
}

/// The stone maps' size, in pixels a side.
const STONE_SIZE: usize = 1024;

/// How far up a block the terrain's look reaches where it meets the
/// ground (`TerrainBlend`): just enough to bed it in.
const STONE_BLEND: f64 = 0.3;

/// Writes the stone's maps into the project's `folder` where they aren't
/// there.
fn write_stone_maps(folder: &Path) -> Result<(), String> {
    let paths = stone_maps().map(|file| folder.join(file));
    if paths.iter().all(|path| path.is_file()) {
        return Ok(());
    }
    // Made once a run: a second or so of work.
    static MADE: std::sync::OnceLock<Result<[Vec<u8>; 3], String>> = std::sync::OnceLock::new();
    let files = MADE.get_or_init(encoded_stone_maps).as_ref()?;
    for (path, bytes) in paths.iter().zip(files) {
        std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The stone's maps as JPEG files: colour, normal, occlusion-roughness.
fn encoded_stone_maps() -> Result<[Vec<u8>; 3], String> {
    let photo = super::layers::ground_texture_bytes("assets/terrain/textures/rock_color.jpg")
        .ok_or("no built-in rock_color")?;
    let photo = image::load_from_memory(photo)
        .map_err(|e| e.to_string())?
        .to_rgb8();
    let maps = cliff_stone::stone_maps(
        STONE_SIZE,
        Some(&cliff_stone::Photo {
            rgb: photo.as_raw(),
            width: photo.width() as usize,
            height: photo.height() as usize,
        }),
    );
    let side = maps.size as u32;
    let encode = |pixels: &[[u8; 3]]| -> Result<Vec<u8>, String> {
        let raw: Vec<u8> = pixels.iter().flatten().copied().collect();
        let picture = image::RgbImage::from_raw(side, side, raw).ok_or("a stone map's size")?;
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92)
            .encode_image(&picture)
            .map_err(|e| e.to_string())?;
        Ok(bytes)
    };
    Ok([
        encode(&maps.color)?,
        encode(&maps.normal)?,
        encode(&maps.orm)?,
    ])
}

/// The turf lip's and its soil's maps beside the models: the ground's own
/// grass and dirt (colour and normal), as (material, files, built-in
/// source files).
const TURF_MAPS: [(&str, [&str; 2], [&str; 2]); 2] = [
    (
        cliff_face::TURF_MATERIAL,
        ["CliffTurf_color.jpg", "CliffTurf_normal.jpg"],
        [
            "assets/terrain/textures/grass_color.jpg",
            "assets/terrain/textures/grass_normal.jpg",
        ],
    ),
    (
        cliff_face::SOIL_MATERIAL,
        ["CliffSoil_color.jpg", "CliffSoil_normal.jpg"],
        [
            "assets/terrain/textures/dirt_color.jpg",
            "assets/terrain/textures/dirt_normal.jpg",
        ],
    ),
];

/// Writes the turf's maps into the project's `folder` where they aren't
/// there.
fn write_turf_maps(folder: &Path) -> Result<(), String> {
    for (_, files, sources) in TURF_MAPS {
        for (file, source) in files.iter().zip(sources) {
            let path = folder.join(file);
            if path.is_file() {
                continue;
            }
            let bytes = super::layers::ground_texture_bytes(source)
                .ok_or_else(|| format!("no built-in {source}"))?;
            std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The streak pictures' files, beside the models.
fn streak_file(index: usize) -> String {
    format!("CliffStreak{}.png", index + 1)
}

/// Writes the streak pictures into the project's `folder` where they
/// aren't there.
fn write_streak_pictures(folder: &Path) -> Result<(), String> {
    for index in 0..cliff_face::STREAK_PICTURES {
        let path = folder.join(streak_file(index));
        if path.is_file() {
            continue;
        }
        let (w, h, pixels) = cliff_face::streak_picture(index);
        let raw: Vec<u8> = pixels.into_iter().flatten().collect();
        let picture = image::RgbaImage::from_raw(w, h, raw).ok_or("a streak picture's size")?;
        picture.save(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Writes `model` into the project's `folder`, named for what it holds (a
/// cliff shaped the same way again writes nothing new, and undo finds the
/// file it had). Its mesh's path in the project.
fn write_face_model(folder: &Path, model: &FaceModel) -> Result<String, String> {
    let maps: Vec<(String, MaterialMaps)> = (0..STONES.len())
        .map(|stone| {
            let [color, normal, orm] = stone_maps();
            (
                cliff_face::stone_material(stone),
                MaterialMaps {
                    base_color: Some(color),
                    normal: Some(normal),
                    metal_rough: Some(orm.clone()),
                    occlusion: Some(orm),
                    ..MaterialMaps::default()
                },
            )
        })
        .chain(TURF_MAPS.iter().map(|(material, [color, normal], _)| {
            (
                (*material).to_owned(),
                MaterialMaps {
                    base_color: Some((*color).to_owned()),
                    normal: Some((*normal).to_owned()),
                    ..MaterialMaps::default()
                },
            )
        }))
        .collect();
    let glb = axcenity_mesh_edit::write_objects_glb(&model.objects, &maps);
    // FNV-1a over the file.
    let hash = glb.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let file = format!("CliffFace_{hash:016x}.glb");
    let path = folder.join(&file);
    if !path.is_file() {
        std::fs::write(&path, glb).map_err(|e| e.to_string())?;
    }
    Ok(format!("{DEBRIS_FOLDER}/{file}"))
}

impl EditorApp {
    /// Builds the face of the cliff `made` just shaped as `planned` into
    /// `terrain` from rock blocks, in a new [`CLIFF_ROCKS`] model, and lays
    /// the soil over the top ones, after taking away the rocks an earlier
    /// cliff stood within its band (shaping it again doesn't pile them
    /// up). Writes their models into the project. How many blocks it
    /// stood.
    pub(super) fn stand_cliff_rocks(
        &mut self,
        terrain: InstanceId,
        made: &Coast,
        planned: &CoastPlan,
    ) -> usize {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A cliff's rocks are models written into the project: save the project first, then shape the cliff again for its rocks.",
            );
            return 0;
        };
        let Some(placement) = self.world.get(terrain).and_then(Placement::of) else {
            return 0;
        };
        let Some(data) = self.world.terrain(terrain) else {
            return 0;
        };
        let rocks = coast_rocks::cliff_rocks(data, &placement, made, planned);
        self.take_cliff_rocks_along(&planned.curve, land_reach(made));
        if rocks.is_empty() {
            return 0;
        }
        let folder = project.join(DEBRIS_FOLDER);
        let written = std::fs::create_dir_all(&folder)
            .map_err(|e| e.to_string())
            .and_then(|()| write_stone_maps(&folder))
            .and_then(|()| write_turf_maps(&folder))
            .and_then(|()| write_streak_pictures(&folder))
            .and_then(|()| {
                cliff_face::face_models(&rocks)
                    .into_iter()
                    .map(|model| Ok((write_face_model(&folder, &model)?, model)))
                    .collect::<Result<Vec<_>, String>>()
            });
        let turf = written.as_ref().map_err(Clone::clone).and_then(|_| {
            cliff_face::turf_models(&rocks)
                .into_iter()
                .map(|model| Ok((write_face_model(&folder, &model)?, model)))
                .collect::<Result<Vec<_>, String>>()
        });
        let turf = match turf {
            Ok(turf) => turf,
            Err(err) => {
                self.output
                    .error(format!("Could not write the cliff's turf: {err}"));
                return 0;
            }
        };
        let models = match written {
            Ok(models) => models,
            Err(err) => {
                self.output
                    .error(format!("Could not write the cliff's rocks: {err}"));
                return 0;
            }
        };
        let workspace = self.world.workspace();
        let Ok(holder) = self.world.create(ClassName::Model) else {
            return 0;
        };
        let _ = self.world.set_name(holder, CLIFF_ROCKS);
        let _ = self.world.set_parent(holder, Some(workspace));
        let line = planned
            .curve
            .iter()
            .map(|p| format!("{} {}", p.x, p.y))
            .collect::<Vec<_>>()
            .join(";");
        let _ = self
            .world
            .set_attribute(holder, LINE_ATTRIBUTE, Some(Value::String(line)));
        let _ = self.world.set_attribute(
            holder,
            REACH_ATTRIBUTE,
            Some(Value::Number(f64::from(land_reach(made)))),
        );
        for (mesh_id, model) in &models {
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
            let _ = self.world.set_name(part, "Cliff Face");
            for (name, value) in [
                ("MeshId", Value::String(mesh_id.clone())),
                ("Size", v(model.size)),
                ("Position", v(model.middle)),
                ("Anchored", Value::Bool(true)),
                ("TerrainBlend", Value::Number(STONE_BLEND)),
            ] {
                let _ = self.world.set_property(part, name, value);
            }
            let _ = self.world.set_parent(part, Some(holder));
        }
        // The turf over the lip: drawn, not collided with (grass grows on
        // the soil under it).
        for (mesh_id, model) in &turf {
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
            let _ = self.world.set_name(part, "Cliff Turf");
            for (name, value) in [
                ("MeshId", Value::String(mesh_id.clone())),
                ("Size", v(model.size)),
                ("Position", v(model.middle)),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
            ] {
                let _ = self.world.set_property(part, name, value);
            }
            let _ = self.world.set_parent(part, Some(holder));
        }
        // Stains running down from the cracks.
        for streak in cliff_face::streaks(&rocks) {
            let Ok(decal) = self.world.create(ClassName::ProjectedDecal) else {
                continue;
            };
            let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
            let _ = self.world.set_name(decal, "Cliff Streak");
            for (name, value) in [
                (
                    "Texture",
                    Value::String(format!("{DEBRIS_FOLDER}/{}", streak_file(streak.picture))),
                ),
                ("Size", v(streak.size)),
                ("Position", v(streak.middle)),
                ("Orientation", v(streak.orientation)),
                (
                    "Transparency",
                    Value::Number(f64::from(streak.transparency)),
                ),
                ("FadeAngle", Value::Number(60.0)),
            ] {
                let _ = self.world.set_property(decal, name, value);
            }
            let _ = self.world.set_parent(decal, Some(holder));
        }
        // The soil over the top blocks, out to a ragged edge.
        if let Some(data) = self.world.terrain_mut(terrain) {
            coast_rocks::lay_soil(data, &placement, &rocks, made.water);
            // (The coast's own paint where there's no gravel layer: the
            // grass mustn't reach the water.)
            if let Some(layer) = made.foot_paint.or(made.paint) {
                coast_rocks::paint_scree(data, &placement, &rocks, layer);
            }
        }
        // Grass and shrubs along the soil's edge and on the ledges.
        let plants = match self.world.terrain(terrain) {
            Some(data) => coast_plants::lip_plants(&rocks, |x, z| placement.ground_y(data, x, z)),
            None => Vec::new(),
        };
        for kind in [LipKind::Grass, LipKind::Sedge, LipKind::Shrub] {
            if let Err(err) = super::plants::write_plant(&project, lip_model(kind).0) {
                self.output
                    .error(format!("Could not write the cliff's plants: {err}"));
                return rocks.len();
            }
        }
        for plant in &plants {
            let Ok(part) = self.world.create(ClassName::MeshPart) else {
                continue;
            };
            let v = |v: Vec3| Value::Vector3(Vector3::new(v.x, v.y, v.z));
            let (middle, size) = lip_box(plant);
            let _ = self.world.set_name(part, "Cliff Plant");
            for (name, value) in [
                ("MeshId", Value::String(lip_model(plant.kind).0.to_owned())),
                ("Size", v(size)),
                ("Position", v(middle)),
                ("Orientation", v(Vec3::new(-plant.lean, plant.yaw, 0.0))),
                ("Anchored", Value::Bool(true)),
                ("CanCollide", Value::Bool(false)),
                ("CastShadow", Value::Bool(true)),
            ] {
                let _ = self.world.set_property(part, name, value);
            }
            let _ = self.world.set_parent(part, Some(holder));
        }
        rocks.len()
    }

    /// The land of each earlier cliff with blocks that a coast along
    /// `curve` reaching `reach` either side of it would leave standing:
    /// a coast shaped beside one leaves it be ([`coast::keep`]).
    pub(super) fn kept_cliffs(&self, curve: &[Vec2], reach: f32) -> Vec<Kept> {
        let workspace = self.world.workspace();
        let Some(children) = self.world.get(workspace).map(|w| w.children().to_vec()) else {
            return Vec::new();
        };
        children
            .into_iter()
            .filter_map(|id| {
                let model = self.world.get(id).filter(|m| m.name() == CLIFF_ROCKS)?;
                let Some(Value::String(line)) = model.attribute(LINE_ATTRIBUTE) else {
                    return None;
                };
                let reach_kept = model
                    .attribute(REACH_ATTRIBUTE)
                    .and_then(Value::as_number)?;
                // Its own cliff shaped again (or another along it) takes
                // its blocks' place.
                let replaced = model.children().iter().any(|&piece| {
                    self.world
                        .get(piece)
                        .and_then(|p| p.property("Position"))
                        .and_then(Value::as_vector3)
                        .and_then(|at| distance_beside(curve, Vec2::new(at.x, at.z)))
                        .is_some_and(|d| d <= reach)
                });
                let curve: Vec<Vec2> = line
                    .split(';')
                    .filter_map(|pair| {
                        let mut xz = pair.split(' ').map(|v| v.parse::<f32>().ok());
                        Some(Vec2::new(xz.next()??, xz.next()??))
                    })
                    .collect();
                (!replaced && curve.len() >= 2).then_some(Kept {
                    curve,
                    reach: reach_kept as f32,
                })
            })
            .collect()
    }

    /// Takes away the pieces of every [`CLIFF_ROCKS`] model in the
    /// Workspace standing within `reach` of the line through `curve`, and
    /// any such model left empty.
    fn take_cliff_rocks_along(&mut self, curve: &[Vec2], reach: f32) {
        let workspace = self.world.workspace();
        let models: Vec<InstanceId> = self
            .world
            .get(workspace)
            .map(|w| w.children().to_vec())
            .unwrap_or_default()
            .into_iter()
            .filter(|&id| self.world.get(id).is_some_and(|i| i.name() == CLIFF_ROCKS))
            .collect();
        for model in models {
            let pieces = self
                .world
                .get(model)
                .map(|m| m.children().to_vec())
                .unwrap_or_default();
            for piece in &pieces {
                let near = self
                    .world
                    .get(*piece)
                    .and_then(|p| p.property("Position"))
                    .and_then(Value::as_vector3)
                    .and_then(|at| distance_beside(curve, Vec2::new(at.x, at.z)))
                    .is_some_and(|distance| distance <= reach);
                if near {
                    let _ = self.world.destroy(*piece);
                }
            }
            if self
                .world
                .get(model)
                .is_some_and(|m| m.children().is_empty())
            {
                let _ = self.world.destroy(model);
            }
        }
    }
}

/// How far either side of a cliff's line its blocks and the land they
/// stand on reach.
pub(super) fn land_reach(made: &Coast) -> f32 {
    let (inland, out) = made.band();
    inland.max(out) + 2.0
}
