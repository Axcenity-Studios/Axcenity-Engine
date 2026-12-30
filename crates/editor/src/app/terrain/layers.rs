use super::*;

/// The built-in ground textures (`assets/terrain/textures/README.md`), by
/// their path in a project.
macro_rules! ground_textures {
    ($($name:literal),*) => {
        [$(
            (concat!("assets/terrain/textures/", $name, "_color.jpg"),
             include_bytes!(concat!("../../../../../assets/terrain/textures/", $name, "_color.jpg")).as_slice()),
            (concat!("assets/terrain/textures/", $name, "_normal.jpg"),
             include_bytes!(concat!("../../../../../assets/terrain/textures/", $name, "_normal.jpg")).as_slice()),
            (concat!("assets/terrain/textures/", $name, "_height_rough_ao.jpg"),
             include_bytes!(concat!("../../../../../assets/terrain/textures/", $name, "_height_rough_ao.jpg")).as_slice()),
        )*]
    };
}
const GROUND_TEXTURE_BYTES: [(&str, &[u8]); 48] = ground_textures!(
    "grass",
    "dirt",
    "rock",
    "sand",
    "snow",
    "mud",
    "gravel",
    "leaf_litter",
    "needle_litter",
    "swamp_mud",
    "dune_sand",
    "forest_moss",
    "beach_sand",
    "path_gravel",
    "packed_earth",
    "bark_mulch"
);

/// The built-in maps an older engine wrote into projects, by file name
/// (without `.jpg`), byte length and FNV-1a hash. Before 2026-12-23 the
/// colour maps' broad light and dark patches lined up in stripes across a
/// field. Before 2026-12-24 Gravel's normal map leaned 0.44 to one corner
/// (its source is sRGB-encoded) and Snow's and Needle Litter's about 0.15
/// and 0.1, so the anti-tiling's quarter-turned hexagons were lit light
/// and dark in turn. Before 2026-12-25 Rock's dark crack cluster, Snow's
/// tracks, Dirt's clay lump, Sand's hollow, Gravel's ring and the broad patches of Mud, Swamp Mud,
/// Gravel and Sand came back once a copy (`bake.py` `BREAK_UP`, `MARKS`,
/// `PATCHES`). A project's copy that is still byte for byte one of
/// these was never repainted, so [`refresh_old_ground_textures`] puts
/// today's in its place.
const OLD_GROUND_MAPS: [(&str, usize, u64); 31] = [
    ("grass_color", 491_745, 0x6071_49e6_a12b_a75f),
    ("dirt_color", 485_191, 0x4518_9ed1_9fc0_7292),
    ("rock_color", 345_588, 0xcd1b_2b58_ad4e_bf37),
    ("sand_color", 402_799, 0x89fe_6999_ef53_9eb9),
    ("snow_color", 241_088, 0x269b_7472_ba0e_9be0),
    ("mud_color", 356_594, 0x2ba7_c004_9c60_59df),
    ("gravel_color", 542_404, 0xb67a_19b8_422f_fc46),
    ("gravel_normal", 602_161, 0x954d_d6a4_c718_554d),
    ("snow_normal", 524_513, 0xd0c4_049e_2fbf_6c31),
    ("needle_litter_normal", 735_023, 0x8179_d119_3f88_0c15),
    ("rock_color", 346_930, 0xf317_b176_b682_d9a8),
    ("rock_normal", 272_277, 0xa833_e06d_3301_aaa8),
    ("rock_height_rough_ao", 271_272, 0x0253_5229_27f4_2263),
    ("dirt_color", 485_058, 0x05d2_4dff_c322_d06a),
    ("dirt_normal", 608_224, 0x6a5a_c74e_fa59_4c59),
    ("dirt_height_rough_ao", 277_199, 0x8102_7c3e_9752_e6f8),
    ("mud_color", 354_705, 0xdd36_6359_9989_dba9),
    ("mud_normal", 695_279, 0xa7df_cb80_2a00_d010),
    ("mud_height_rough_ao", 350_418, 0xaab0_94c4_4fdb_f53d),
    ("swamp_mud_color", 327_843, 0xf233_bf3c_d6b0_e986),
    ("swamp_mud_normal", 709_641, 0xf488_d345_6f46_2919),
    ("swamp_mud_height_rough_ao", 234_158, 0xd1c6_c233_e0a8_ba36),
    ("gravel_color", 541_697, 0x7cea_0f69_fd26_624b),
    ("gravel_normal", 729_973, 0x78b5_99c6_7144_ac1f),
    ("gravel_height_rough_ao", 240_127, 0x6b59_18dc_2e97_4d82),
    ("sand_color", 403_048, 0x11e1_bc26_a012_be77),
    ("sand_normal", 486_637, 0xe250_41e7_08dd_78cc),
    ("sand_height_rough_ao", 145_260, 0x9b0d_c81d_89cd_5d35),
    ("snow_color", 241_931, 0x2d93_19b0_cc74_01c9),
    ("snow_normal", 516_917, 0xc66a_1847_9bc5_ce81),
    ("snow_height_rough_ao", 120_993, 0x6266_c5e7_4e8b_6718),
];

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Replaces each built-in ground map in the project in `folder`
/// that is an older engine's, unchanged, with today's. Returns the project
/// paths it replaced (their pictures need reading again).
pub(in crate::app) fn refresh_old_ground_textures(folder: &Path) -> Vec<String> {
    let mut replaced = Vec::new();
    for (name, length, hash) in OLD_GROUND_MAPS {
        let file = format!("assets/terrain/textures/{name}.jpg");
        let path = folder.join(&file);
        let old = std::fs::metadata(&path).is_ok_and(|meta| meta.len() == length as u64)
            && std::fs::read(&path).is_ok_and(|bytes| fnv1a(&bytes) == hash);
        let Some((_, bytes)) = GROUND_TEXTURE_BYTES
            .iter()
            .find(|(known, _)| *known == file)
        else {
            continue;
        };
        if old && std::fs::write(&path, bytes).is_ok() {
            replaced.push(file);
        }
    }
    replaced
}

/// The built-in ground texture at `file` (a path in a project), if it is
/// one: the debris baker reads the sand and snow (`app/debris.rs`).
pub(in crate::app) fn ground_texture_bytes(file: &str) -> Option<&'static [u8]> {
    GROUND_TEXTURE_BYTES
        .iter()
        .find(|(known, _)| *known == file)
        .map(|(_, bytes)| *bytes)
}

/// Writes the built-in ground textures `name` into the project in
/// `folder`, where they aren't there already (a project's own edit of one
/// is kept).
fn write_ground_textures(folder: &Path, name: &str) -> std::io::Result<()> {
    for file in crate::terrain_studio::ground_texture_files(name) {
        if !write_ground_texture(folder, &file)? {
            return Err(std::io::Error::other(format!("no built-in texture {file}")));
        }
    }
    Ok(())
}

/// Writes the built-in ground texture at `file` (a path in a project) into
/// the project in `folder` if it isn't there. False when `file` isn't one
/// of the built-in textures.
pub(super) fn write_ground_texture(folder: &Path, file: &str) -> std::io::Result<bool> {
    let Some((_, bytes)) = GROUND_TEXTURE_BYTES
        .iter()
        .find(|(known, _)| *known == file)
    else {
        return Ok(false);
    };
    let path = folder.join(file);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, bytes)?;
    }
    Ok(true)
}

/// A new TerrainLayer like `preset`, outside the tree, named so no child
/// of `terrain` has its name. Its built-in textures are written into the
/// project in `folder` first; without a project, or if they can't be
/// written, it's the preset's plain colour.
pub(in crate::app) fn new_layer(
    world: &mut World,
    folder: Option<&Path>,
    terrain: InstanceId,
    preset: &LayerPreset,
    height: f32,
) -> Option<InstanceId> {
    let textured = preset.textures.is_some_and(|name| {
        folder.is_some_and(|folder| write_ground_textures(folder, name).is_ok())
    });
    let plain;
    let preset = if textured || preset.textures.is_none() {
        preset
    } else {
        plain = LayerPreset {
            textures: None,
            ..*preset
        };
        &plain
    };
    let layer = world.create(ClassName::TerrainLayer).ok()?;
    for (property, value) in preset.properties(height) {
        world
            .set_property(layer, property, value)
            .expect("presets set TerrainLayer properties");
    }
    let name = tree::unique_name(world, terrain, preset.name);
    world.set_name(layer, name).expect("just made");
    Some(layer)
}

/// The property edits that put the texture at `path` in a layer's maps.
pub(super) fn layer_map_edits(roles: &[axcenity_assets::TextureRole], path: &str) -> Vec<Edit> {
    use axcenity_assets::MapSlot;
    let file = || Value::String(path.to_owned());
    let channel = |role: &axcenity_assets::TextureRole| {
        Value::TextureChannel(match role.channel {
            axcenity_assets::Channel::Red => TextureChannel::Red,
            axcenity_assets::Channel::Green => TextureChannel::Green,
            axcenity_assets::Channel::Blue => TextureChannel::Blue,
            axcenity_assets::Channel::Alpha => TextureChannel::Alpha,
        })
    };
    let mut edits = Vec::new();
    for role in roles {
        match role.slot {
            MapSlot::BaseColor => {
                edits.push(Edit::Property("ColorMap", file()));
                // The map is the color: no tint over it.
                edits.push(Edit::Property(
                    "Color",
                    Value::Color3(Color3::new(1.0, 1.0, 1.0)),
                ));
            }
            MapSlot::Normal => {
                edits.push(Edit::Property("NormalMap", file()));
                edits.push(Edit::Property(
                    "NormalMapDirectX",
                    Value::Bool(role.flip_green),
                ));
            }
            MapSlot::Roughness => {
                edits.push(Edit::Property("RoughnessMap", file()));
                edits.push(Edit::Property("RoughnessChannel", channel(role)));
                edits.push(Edit::Property("InvertRoughness", Value::Bool(role.invert)));
            }
            MapSlot::Metalness => {
                edits.push(Edit::Property("MetalnessMap", file()));
                edits.push(Edit::Property("MetalnessChannel", channel(role)));
            }
            MapSlot::Occlusion => {
                edits.push(Edit::Property("AmbientOcclusionMap", file()));
                edits.push(Edit::Property("AmbientOcclusionChannel", channel(role)));
            }
            MapSlot::Height => edits.push(Edit::Property("HeightMap", file())),
            // Terrain layers have no glow, see-through or specular maps.
            MapSlot::Emissive | MapSlot::Opacity | MapSlot::Specular => {}
        }
    }
    edits
}

impl EditorApp {
    /// Adds layers to the end of `terrain`'s, as one undo step. Layers past
    /// the most a terrain draws aren't added.
    pub(super) fn add_terrain_layers(
        &mut self,
        terrain: InstanceId,
        presets: &[LayerPreset],
        label: String,
    ) {
        let Some(instance) = self.world.get(terrain) else {
            return;
        };
        let height = instance
            .property("Size")
            .and_then(Value::as_vector3)
            .map_or(128.0, |size| size.y);
        let room = MAX_TERRAIN_LAYERS.saturating_sub(materials::layers(&self.world, terrain).len());
        if presets.len() > room {
            self.output.warning(format!(
                "A terrain draws up to {MAX_TERRAIN_LAYERS} layers, so only {room} more {} added.",
                if room == 1 { "was" } else { "were" }
            ));
        }
        let mut moves = Vec::new();
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        for preset in presets.iter().take(room) {
            let Some(layer) =
                new_layer(&mut self.world, folder.as_deref(), terrain, preset, height)
            else {
                continue;
            };
            let index = self.world.get(terrain).map_or(0, |t| t.children().len());
            let place = Place {
                parent: terrain,
                index,
            };
            if history::put(&mut self.world, layer, Some(place)).is_ok() {
                moves.push(Move {
                    id: layer,
                    before: None,
                    after: Some(place),
                });
            }
        }
        if !moves.is_empty() {
            self.history.record_tree(&mut self.world, label, moves);
        }
    }

    /// Swaps a layer with the one before (`up`) or after it (or a scatter
    /// rule with the rule before or after it).
    pub(super) fn move_terrain_layer(&mut self, layer: InstanceId, up: bool) {
        let Some(place) = history::place_of(&self.world, layer) else {
            return;
        };
        let Some(siblings) = self.world.get(place.parent).map(|p| p.children().to_vec()) else {
            return;
        };
        let class = self.world.get(layer).map(|i| i.class());
        let is_layer = |id: &InstanceId| self.world.get(*id).map(|i| i.class()) == class;
        // Taking the layer out first moves later siblings back one, so
        // going down, the next layer's index is where it ends up after it.
        let index = if up {
            siblings[..place.index].iter().rposition(is_layer)
        } else {
            siblings[place.index + 1..]
                .iter()
                .position(is_layer)
                .map(|offset| place.index + 1 + offset)
        };
        let Some(index) = index else {
            return;
        };
        let name = self
            .world
            .get(layer)
            .map_or(String::new(), |l| l.name().to_string());
        let label = format!("Move {name} {}", if up { "Up" } else { "Down" });
        self.place(
            layer,
            Some(Place {
                parent: place.parent,
                index,
            }),
            label,
        );
    }

    /// Picks texture files and puts each in the layer's maps its name says
    /// (BaseColor, Normal, ORM…), as one undo step.
    pub(super) fn import_texture_set(&mut self, layer: InstanceId) {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let Some(files) = rfd::FileDialog::new()
            .set_title("Choose a material's textures")
            .add_filter("Texture", &axcenity_assets::TEXTURE_EXTENSIONS)
            .set_directory(&folder)
            .pick_files()
        else {
            return;
        };
        let mut edits = Vec::new();
        let mut unknown = Vec::new();
        let mut known = Vec::new();
        for file in files {
            let file_name = file
                .file_name()
                .map_or(String::new(), |name| name.to_string_lossy().into_owned());
            let roles = axcenity_assets::texture_roles(&file_name);
            if roles.is_empty() {
                unknown.push(file_name);
            } else {
                known.push((file, roles));
            }
        }
        // A download's maps go in a folder of their own, with a texture set.
        let picked: Vec<PathBuf> = known.iter().map(|(file, _)| file.clone()).collect();
        let import = axcenity_assets::import_textures(
            &folder,
            &picked,
            axcenity_assets::PROJECT_TEXTURES_FOLDER,
            axcenity_assets::PROJECT_TEXTURES_FOLDER,
        );
        for ((file, result), (_, roles)) in import.files.iter().zip(&known) {
            match result {
                Ok(path) => edits.extend(layer_map_edits(roles, path)),
                Err(err) => self.output.error(format!(
                    "Could not use `{}`: {}",
                    file.display(),
                    super::super::files::chain(err)
                )),
            }
        }
        for set in import.sets {
            if let Err(err) = set {
                self.output
                    .error(format!("Could not save a texture set: {err}"));
            }
        }
        if !unknown.is_empty() {
            self.output.warning(format!(
                "Skipped {}: their names don't say which map they are (such as `Rock_Normal.png`).",
                unknown.join(", ")
            ));
        }
        if edits.is_empty() {
            return;
        }
        let name = self
            .world
            .get(layer)
            .map_or(String::new(), |l| l.name().to_string());
        self.change(
            layer,
            Field::Property("ColorMap"),
            format!("Import Textures into {name}"),
            edits,
        );
        self.history.seal();
    }

    /// Copies the selected SurfaceAppearance's maps into the layer.
    pub(super) fn copy_surface_appearance(&mut self, layer: InstanceId) {
        let source = self.selection.iter().copied().find(|&id| {
            self.world.get(id).map(|i| i.class()) == Some(ClassName::SurfaceAppearance)
        });
        let Some(source) = source.and_then(|id| self.world.get(id)) else {
            self.output.info(
                "Select a SurfaceAppearance in the Explorer first (Ctrl+click it to keep the layer \
                 open), then copy its maps.",
            );
            return;
        };
        const COPIED: [&str; 12] = [
            "Color",
            "ColorMap",
            "NormalMap",
            "RoughnessMap",
            "MetalnessMap",
            "AmbientOcclusionMap",
            "NormalStrength",
            "NormalMapDirectX",
            "RoughnessChannel",
            "InvertRoughness",
            "MetalnessChannel",
            "AmbientOcclusionChannel",
        ];
        let edits: Vec<Edit> = COPIED
            .into_iter()
            .filter_map(|name| Some(Edit::Property(name, source.property(name)?.clone())))
            .collect();
        let name = self
            .world
            .get(layer)
            .map_or(String::new(), |l| l.name().to_string());
        self.change(
            layer,
            Field::Property("ColorMap"),
            format!("Copy Material into {name}"),
            edits,
        );
        self.history.seal();
    }
}

impl EditorApp {
    /// Puts back the roughness, metalness and normal strength that suit the
    /// layer's maps, as one undo step.
    pub(super) fn auto_layer_settings(&mut self, layer: InstanceId) {
        let Some(instance) = self.world.get(layer) else {
            return;
        };
        let name = instance.name().to_owned();
        let edits = crate::app::texture_set::auto_layer_settings(instance)
            .into_iter()
            .map(|(property, value)| Edit::Property(property, value))
            .collect();
        self.change(
            layer,
            Field::Property("Roughness"),
            format!("Auto Settings for {name}"),
            edits,
        );
        self.history.seal();
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::*;

    #[test]
    fn every_built_in_ground_normal_map_lies_flat_on_average() {
        // The anti-tiling turns each hexagon of a layer a quarter turn its
        // own way, so a map that leans as a whole lights one hexagon and
        // shades the next (the honeycomb on Gravel, 2026-12-24).
        for (file, bytes) in GROUND_TEXTURE_BYTES {
            if !file.ends_with("_normal.jpg") {
                continue;
            }
            let map = image::load_from_memory(bytes).unwrap().to_rgb8();
            let mut lean = [0.0f64; 2];
            for pixel in map.pixels() {
                for (sum, value) in lean.iter_mut().zip(pixel.0) {
                    *sum += f64::from(value) / 127.5 - 1.0;
                }
            }
            let count = f64::from(map.width() * map.height());
            let lean = lean.map(|sum| sum / count);
            assert!(
                lean[0].abs() < 0.03 && lean[1].abs() < 0.03,
                "{file} leans {lean:?}"
            );
        }
    }

    #[test]
    fn todays_ground_colours_and_a_repainted_one_are_left_alone() {
        // None of today's maps passes for an old one, or every open would
        // write it again.
        for (name, ..) in OLD_GROUND_MAPS {
            let file = format!("assets/terrain/textures/{name}.jpg");
            let (_, bytes) = GROUND_TEXTURE_BYTES
                .iter()
                .find(|(known, _)| *known == file)
                .unwrap();
            assert!(
                OLD_GROUND_MAPS
                    .iter()
                    .all(|(_, _, hash)| fnv1a(bytes) != *hash),
                "{name}"
            );
        }
        let folder =
            std::env::temp_dir().join(format!("axcenity-old-ground-{}", std::process::id()));
        let textures = folder.join("assets/terrain/textures");
        std::fs::create_dir_all(&textures).unwrap();
        write_ground_texture(&folder, "assets/terrain/textures/grass_color.jpg").unwrap();
        std::fs::write(textures.join("dirt_color.jpg"), b"repainted").unwrap();
        assert!(refresh_old_ground_textures(&folder).is_empty());
        assert_eq!(
            std::fs::read(textures.join("dirt_color.jpg")).unwrap(),
            b"repainted"
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
