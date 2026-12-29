//! The Coast tool's rock blocks on a cliff (`terrain::coast_rocks`): its
//! face, its wet band and its rubble as flat-faced solids
//! (`procedural::cliff_face`), a model a stretch of it in a Model named
//! [`CLIFF_ROCKS`], all one stone (the terrain's rock texture), and the
//! soil laid over the top blocks.

use std::path::Path;

use axcenity_mesh_edit::MaterialMaps;
use axcenity_procedural::cliff_face::{self, FaceModel};
use axcenity_terrain::coast::{Coast, CoastPlan, Kept, distance_beside};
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

/// The stone's maps, written beside the models: the terrain's rock
/// photograph (`assets/terrain/textures/rock_*`), so the blocks are the
/// same stone as the rock painted on the terrain round them.
const STONE_MAPS: [&str; 3] = [
    "CliffStone_color.jpg",
    "CliffStone_normal.jpg",
    "CliffStone_orm.jpg",
];

/// How far up a block the terrain's look reaches where it meets the
/// ground (`TerrainBlend`): just enough to bed it in.
const STONE_BLEND: f64 = 0.3;

/// Writes the stone's maps into the project's `folder` where they aren't
/// there: the rock photograph's colour and normal maps as they are, and
/// its height, roughness and occlusion map packed as glTF's occlusion,
/// roughness and metalness.
fn write_stone_maps(folder: &Path) -> Result<(), String> {
    let [color, normal, orm] = STONE_MAPS.map(|file| folder.join(file));
    let built_in = |name: &str| {
        super::layers::ground_texture_bytes(&format!("assets/terrain/textures/rock_{name}.jpg"))
            .ok_or_else(|| format!("no built-in rock_{name}"))
    };
    if !color.is_file() {
        std::fs::write(&color, built_in("color")?).map_err(|e| e.to_string())?;
    }
    if !normal.is_file() {
        std::fs::write(&normal, built_in("normal")?).map_err(|e| e.to_string())?;
    }
    if !orm.is_file() {
        let packed = image::load_from_memory(built_in("height_rough_ao")?)
            .map_err(|e| e.to_string())?
            .to_rgb8();
        let mut out = image::RgbImage::new(packed.width(), packed.height());
        for (to, from) in out.pixels_mut().zip(packed.pixels()) {
            // Height, roughness, occlusion to occlusion, roughness, metal.
            *to = image::Rgb([from[2], from[1], 0]);
        }
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 92)
            .encode_image(&out)
            .map_err(|e| e.to_string())?;
        std::fs::write(&orm, bytes).map_err(|e| e.to_string())?;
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
            let [color, normal, orm] = STONE_MAPS.map(str::to_owned);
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
            .and_then(|()| write_streak_pictures(&folder))
            .and_then(|()| {
                cliff_face::face_models(&rocks)
                    .into_iter()
                    .map(|model| Ok((write_face_model(&folder, &model)?, model)))
                    .collect::<Result<Vec<_>, String>>()
            });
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
            coast_rocks::lay_soil(data, &placement, &rocks);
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
