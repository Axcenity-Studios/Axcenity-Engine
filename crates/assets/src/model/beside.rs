//! Texture maps in a model's folder that the model file doesn't name.
//!
//! Scanned-asset downloads (Megascans, Poly Haven, texture sites) ship a
//! model with its maps as loose files beside it, named for what they are
//! (`Rock_4K_BaseColor.jpg`, `Rock_4K_Roughness.jpg`), and often a model
//! whose material links none of them. Each set of maps that share a name
//! ([`texture_pack_name`]) is a pack. A material takes the pack whose name
//! holds its own name, or, when it's the only material without maps and
//! the folder holds one pack, that pack. It's given the pack's maps for the
//! roles it has no map for yet, as if the file had linked them.
//!
//! Some files in a pack say the same thing twice, so one of each is used:
//! roughness over gloss, displacement and never bump (the normal map has
//! a bump map's detail, as for FBX links), and the gloss and
//! specular pair of the older specular workflow only when there's no
//! roughness map. A cavity map isn't used: the occlusion map does its work.
//! The height map is drawn as parallax depth, but not on a material with
//! an opacity map (a leaf's), whose place it takes in the shader.

use std::path::Path;
use std::sync::Arc;

use axcenity_platform::fs;

use super::maps::{self, Role, texture_pack_name};
use super::{Image, ModelMaterial};
use crate::import::TEXTURE_EXTENSIONS;

/// One pack of maps beside a model.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pack {
    /// What its files are named for (`Rock_4K`), as found.
    pub name: String,
    /// [`maps::name_key`] of the name, which a material's name is matched in.
    key: String,
    /// The files to use, best first, each a path inside the model's folder
    /// with `/` between folders, and the role its name says.
    pub maps: Vec<(String, Role)>,
    /// The files that aren't used, and why.
    pub left_out: Vec<(String, MapLeftOut)>,
}

/// Why a map beside a model isn't used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapLeftOut {
    /// Another map in the pack says the same thing better: a gloss map
    /// beside a roughness map, a bump map beside a displacement map.
    SameAs,
    /// The specular workflow's specular colour, which a roughness map
    /// stands in for.
    SpecularWorkflow,
    /// A cavity map: the occlusion map does its work.
    Cavity,
    /// A bump map: finer detail, which the normal map gives.
    Bump,
    /// A height map on a material with an opacity map, whose place it
    /// would take when drawn.
    Height,
    /// The material has that map from its file already.
    Linked,
    /// It couldn't be read (noted in the model's warnings).
    Unreadable,
}

/// What a model's material was given from the maps beside it, for the
/// Import dialog to say.
#[derive(Clone, Debug, PartialEq)]
pub struct MapsFound {
    /// The material's name.
    pub material: String,
    /// The pack's name.
    pub pack: String,
    /// The files used, as paths inside the model's folder.
    pub used: Vec<String>,
    /// The files left out, and why.
    pub left_out: Vec<(String, MapLeftOut)>,
}

/// The folders inside a model's folder that its maps can be in, besides
/// the folder itself (any case: `textures`, `Textures`).
const MAP_FOLDERS: &[&str] = &["textures", "maps"];

/// The packs of maps in `folder` (and its `textures` or `maps` folder),
/// in name order.
pub(crate) fn packs_in(folder: &Path) -> Vec<Pack> {
    let mut files = image_files(folder, "");
    if let Ok(entries) = fs::read_dir(folder) {
        let mut inner: Vec<String> = entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| MAP_FOLDERS.contains(&name.to_lowercase().as_str()))
            .collect();
        inner.sort();
        for name in inner {
            files.extend(image_files(&folder.join(&name), &format!("{name}/")));
        }
    }
    let mut packs: Vec<Pack> = Vec::new();
    for file in files {
        let (Some(name), Some(role)) = (texture_pack_name(&file), maps::role_from_name(&file))
        else {
            continue;
        };
        let key = maps::name_key(&name);
        match packs.iter_mut().find(|pack| pack.key == key) {
            Some(pack) => pack.maps.push((file, role)),
            None => packs.push(Pack {
                name,
                key,
                maps: vec![(file, role)],
                left_out: Vec::new(),
            }),
        }
    }
    for pack in &mut packs {
        sort_out(pack);
    }
    packs.sort_by(|a, b| a.name.cmp(&b.name));
    packs
}

/// The image files the engine reads directly in `folder`, by name, each
/// with `prefix` before it.
fn image_files(folder: &Path, prefix: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            name.rsplit_once('.').is_some_and(|(_, extension)| {
                TEXTURE_EXTENSIONS.contains(&extension.to_lowercase().as_str())
            })
        })
        .map(|name| format!("{prefix}{name}"))
        .collect();
    files.sort();
    files
}

/// Orders a pack's maps best first and takes out the ones that say again
/// what another says.
fn sort_out(pack: &mut Pack) {
    let has_roughness = pack.maps.iter().any(|(_, role)| *role == Role::Roughness);
    let mut maps = std::mem::take(&mut pack.maps);
    maps.sort_by_key(|(file, role)| (rank(*role), file.clone()));
    let mut taken: Vec<Role> = Vec::new();
    for (file, role) in maps {
        let reason = match role {
            Role::Cavity => Some(MapLeftOut::Cavity),
            Role::Specular if has_roughness => Some(MapLeftOut::SpecularWorkflow),
            Role::Glossiness if has_roughness => Some(MapLeftOut::SameAs),
            Role::Height if maps::name_key(&file).contains("bump") => Some(MapLeftOut::Bump),
            // One map for each role (a second height map, a second normal).
            _ if taken.iter().any(|other| same_map(*other, role)) => Some(MapLeftOut::SameAs),
            _ => None,
        };
        match reason {
            Some(reason) => pack.left_out.push((file, reason)),
            None => {
                taken.push(role);
                pack.maps.push((file, role));
            }
        }
    }
}

/// Whether two roles fill the same map.
fn same_map(a: Role, b: Role) -> bool {
    match (a, b) {
        (Role::Normal { .. }, Role::Normal { .. }) => true,
        (Role::BaseColor, Role::Packed(maps::Packing::ColorAlpha))
        | (Role::Packed(maps::Packing::ColorAlpha), Role::BaseColor) => true,
        _ => a == b,
    }
}

/// Which of a pack's maps go first: the base colour, the normal, packed
/// maps before the single ones they hold, roughness before gloss.
fn rank(role: Role) -> u8 {
    match role {
        Role::BaseColor => 0,
        Role::Packed(maps::Packing::ColorAlpha) => 1,
        Role::Normal { .. } => 2,
        Role::Packed(_) => 3,
        Role::Roughness => 4,
        Role::Glossiness => 5,
        Role::Metalness => 6,
        Role::Occlusion => 7,
        Role::Opacity => 8,
        Role::Emissive => 9,
        Role::Specular => 10,
        Role::Height => 11,
        Role::Cavity => 12,
    }
}

impl Pack {
    /// Gives `material` this pack's maps for the roles it has no map for,
    /// each decoded by `image` (`None` if it can't be), and says which.
    pub(crate) fn fill(
        &self,
        material: &mut ModelMaterial,
        mut image: impl FnMut(&str) -> Option<Arc<Image>>,
    ) -> MapsFound {
        let had_maps = material.has_textures();
        let mut found = MapsFound {
            material: material.name.clone(),
            pack: self.name.clone(),
            used: Vec::new(),
            left_out: self.left_out.clone(),
        };
        for (file, role) in &self.maps {
            let reason = if *role == Role::Height && material.opacity_texture.is_some() {
                // It's drawn in the opacity map's place.
                Some(MapLeftOut::Height)
            } else if material.has(*role) {
                Some(MapLeftOut::Linked)
            } else {
                match image(file) {
                    Some(image) => {
                        // A map stands in for the colour, as a linked one
                        // does in FBX: an untextured material's colour isn't
                        // the scan's tint.
                        if !had_maps && matches!(role, Role::BaseColor | Role::Packed(_)) {
                            let alpha = material.base_color[3];
                            material.base_color = [1.0, 1.0, 1.0, alpha];
                        }
                        material.set_map(*role, image);
                        None
                    }
                    None => Some(MapLeftOut::Unreadable),
                }
            };
            match reason {
                Some(reason) => found.left_out.push((file.clone(), reason)),
                None => found.used.push(file.clone()),
            }
        }
        found
    }
}

/// A material, as [`choose`] sees it: its name, and whether the file gives
/// it any texture.
pub(crate) struct Wanting<'a> {
    pub name: &'a str,
    pub has_maps: bool,
}

/// The pack each of `materials` takes from `packs`, if any: the longest
/// pack name that holds the material's name, or the folder's only pack for
/// the only material without maps, unless another material is named for
/// that pack (a plant's leaf maps beside it aren't its untextured stems').
pub(crate) fn choose(packs: &[Pack], materials: &[Wanting<'_>]) -> Vec<Option<usize>> {
    let mapless = materials.iter().filter(|m| !m.has_maps).count();
    let named: Vec<Option<usize>> = materials
        .iter()
        .map(|material| {
            let key = maps::name_key(material.name);
            (key.len() >= 3)
                .then(|| {
                    packs
                        .iter()
                        .enumerate()
                        .filter(|(_, pack)| pack.key.contains(&key))
                        .max_by_key(|(_, pack)| pack.key.len())
                        .map(|(index, _)| index)
                })
                .flatten()
        })
        .collect();
    let only_is_free = packs.len() == 1 && mapless == 1 && !named.contains(&Some(0));
    named
        .iter()
        .zip(materials)
        .map(|(named, material)| named.or((only_is_free && !material.has_maps).then_some(0)))
        .collect()
}

/// The files of `packs` that `chosen` uses, for copying with the model.
pub(crate) fn files_used(packs: &[Pack], chosen: &[Option<usize>]) -> Vec<String> {
    let mut files: Vec<String> = chosen
        .iter()
        .flatten()
        .flat_map(|&index| packs[index].maps.iter().map(|(file, _)| file.clone()))
        .collect();
    files.sort();
    files.dedup();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new folder holding empty files named `files`.
    fn folder_with(files: &[&str]) -> std::path::PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let folder = std::env::temp_dir().join(format!(
            "axcenity-maps-beside-{}-{}",
            axcenity_platform::process_id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&folder);
        for file in files {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"").unwrap();
        }
        folder
    }

    /// The files of a scanned rock download, named as Megascans names them.
    const SCANNED_ROCK: &[&str] = &[
        "Scan_Rock_ab12cd_High.fbx",
        "Scan_Rock_ab12cd_High_4K_AO.jpg",
        "Scan_Rock_ab12cd_High_4K_BaseColor.jpg",
        "Scan_Rock_ab12cd_High_4K_Bump.jpg",
        "Scan_Rock_ab12cd_High_4K_Cavity.jpg",
        "Scan_Rock_ab12cd_High_4K_Displacement.jpg",
        "Scan_Rock_ab12cd_High_4K_Gloss.jpg",
        "Scan_Rock_ab12cd_High_4K_Normal.jpg",
        "Scan_Rock_ab12cd_High_4K_Roughness.jpg",
        "Scan_Rock_ab12cd_High_4K_Specular.jpg",
        "ab12cd.json",
    ];

    #[test]
    fn a_scanned_rocks_maps_are_one_pack_with_one_map_for_each_role() {
        let folder = folder_with(SCANNED_ROCK);
        let packs = packs_in(&folder);
        assert_eq!(packs.len(), 1);
        let pack = &packs[0];
        assert_eq!(pack.name, "Scan_Rock_ab12cd_High");
        let used: Vec<(&str, Role)> = pack.maps.iter().map(|(f, r)| (f.as_str(), *r)).collect();
        assert_eq!(
            used,
            [
                ("Scan_Rock_ab12cd_High_4K_BaseColor.jpg", Role::BaseColor),
                (
                    "Scan_Rock_ab12cd_High_4K_Normal.jpg",
                    Role::Normal { flip_green: false }
                ),
                ("Scan_Rock_ab12cd_High_4K_Roughness.jpg", Role::Roughness),
                ("Scan_Rock_ab12cd_High_4K_AO.jpg", Role::Occlusion),
                ("Scan_Rock_ab12cd_High_4K_Displacement.jpg", Role::Height),
            ]
        );
        let left: Vec<(&str, MapLeftOut)> = pack
            .left_out
            .iter()
            .map(|(f, why)| (f.as_str(), *why))
            .collect();
        assert_eq!(
            left,
            [
                ("Scan_Rock_ab12cd_High_4K_Gloss.jpg", MapLeftOut::SameAs),
                (
                    "Scan_Rock_ab12cd_High_4K_Specular.jpg",
                    MapLeftOut::SpecularWorkflow
                ),
                ("Scan_Rock_ab12cd_High_4K_Bump.jpg", MapLeftOut::Bump),
                ("Scan_Rock_ab12cd_High_4K_Cavity.jpg", MapLeftOut::Cavity),
            ]
        );
    }

    #[test]
    fn a_specular_workflow_pack_keeps_its_gloss_and_specular() {
        let folder = folder_with(&[
            "Old_Crate_Diffuse.png",
            "Old_Crate_Gloss.png",
            "Old_Crate_Spec.png",
        ]);
        let roles: Vec<Role> = packs_in(&folder)[0].maps.iter().map(|(_, r)| *r).collect();
        assert_eq!(roles, [Role::BaseColor, Role::Glossiness, Role::Specular]);
    }

    #[test]
    fn maps_in_a_textures_folder_count_and_other_files_dont() {
        let folder = folder_with(&[
            "Textures/Bench_BaseColor.png",
            "Textures/Bench_Normal.png",
            "readme.txt",
            "Bench_preview.png",
            "Bench_BaseColor.exr",
        ]);
        let packs = packs_in(&folder);
        assert_eq!(packs.len(), 1);
        let files: Vec<&str> = packs[0].maps.iter().map(|(f, _)| f.as_str()).collect();
        assert_eq!(
            files,
            ["Textures/Bench_BaseColor.png", "Textures/Bench_Normal.png"]
        );
    }

    #[test]
    fn a_material_takes_the_pack_named_for_it_or_the_only_pack() {
        let folder = folder_with(&[
            "Bench_Wood_BaseColor.png",
            "Bench_Metal_BaseColor.png",
            "Bench_Metal_Roughness.png",
        ]);
        let packs = packs_in(&folder);
        let materials = [
            Wanting {
                name: "Metal",
                has_maps: false,
            },
            Wanting {
                name: "MatID_1",
                has_maps: false,
            },
        ];
        // "MatID_1" names no pack, and two packs leave the only-pack rule out.
        let chosen = choose(&packs, &materials);
        assert_eq!(
            chosen[0].map(|i| packs[i].name.as_str()),
            Some("Bench_Metal")
        );
        assert_eq!(chosen[1], None);

        let folder = folder_with(SCANNED_ROCK);
        let packs = packs_in(&folder);
        let only = choose(
            &packs,
            &[Wanting {
                name: "MatID_1",
                has_maps: false,
            }],
        );
        assert_eq!(only, [Some(0)]);
        // Two materials without maps can't both be the pack's.
        let two = [
            Wanting {
                name: "Rock",
                has_maps: false,
            },
            Wanting {
                name: "Moss",
                has_maps: false,
            },
        ];
        assert_eq!(choose(&packs, &two), [Some(0), None]);
        // Nor does a material whose file gives it maps take the only pack.
        let linked = choose(
            &packs,
            &[Wanting {
                name: "Stone",
                has_maps: true,
            }],
        );
        assert_eq!(linked, [None]);
        // Nor does an untextured material when another is named for the
        // pack: ivy's stems beside its leaves' maps.
        let folder = folder_with(&[
            "textures/ivy_leaves_normal.jpg",
            "textures/ivy_leaves_orm.jpg",
        ]);
        let packs = packs_in(&folder);
        let ivy = [
            Wanting {
                name: "IvyStems",
                has_maps: false,
            },
            Wanting {
                name: "IvyLeaves",
                has_maps: true,
            },
        ];
        assert_eq!(choose(&packs, &ivy), [None, Some(0)]);
    }
}
