//! Materials that come with the editor (wall finishes, roof coverings):
//! their maps are built in, and using one writes the maps and a material
//! file into the project, so the project stays self-contained and the
//! player needs nothing special to draw them (as `prototype.rs` does for
//! the prototype textures).

use std::io;
use std::path::Path;

use axcenity_assets::{Channel, MapFile, MaterialFile, MaterialMaps, material_json};

/// One built-in material: where it goes in a project and its maps.
pub(crate) struct BuiltInMaterial {
    /// Its material file's project path, such as
    /// `assets/materials/finishes/Red brick.material.json`.
    pub material_file: String,
    /// Its colour map (sRGB), as a project path and the built-in bytes.
    pub color: (String, &'static [u8]),
    /// Its OpenGL normal map.
    pub normal: (String, &'static [u8]),
    /// Roughness in red, occlusion in green and metalness in blue.
    pub rough_ao_metal: (String, &'static [u8]),
    /// How strongly its normal map shows (1 as baked).
    pub normal_strength: f32,
    /// Its colour over the maps: white keeps them as they are, another
    /// gives a coloured material from grey maps (a MeshPart's `Color`
    /// doesn't tint a material file).
    pub tint: [f32; 3],
}

impl BuiltInMaterial {
    /// Its material file: in its tint (white, so a Part's Color tints it),
    /// its maps' values as they are, with repeats hidden by lighter and darker
    /// patches only so courses and joints stay lined up.
    pub(crate) fn file(&self) -> MaterialFile {
        let packed = |channel| MapFile {
            path: Some(self.rough_ao_metal.0.clone()),
            channel: Some(channel),
            ..Default::default()
        };
        MaterialFile {
            color: Some(self.tint),
            metalness: Some(1.0),
            roughness: Some(1.0),
            maps: MaterialMaps {
                color: Some(MapFile::of(self.color.0.clone())),
                normal: Some(MapFile {
                    strength: (self.normal_strength != 1.0).then_some(self.normal_strength),
                    ..MapFile::of(self.normal.0.clone())
                }),
                roughness: Some(packed(Channel::Red)),
                occlusion: Some(packed(Channel::Green)),
                metalness: Some(packed(Channel::Blue)),
                ..Default::default()
            },
            hide_repeats: Some(0.5),
            keep_joints_lined_up: Some(true),
            ..Default::default()
        }
    }

    /// The project paths it writes: its maps and its material file.
    pub fn paths(&self) -> [&str; 4] {
        [
            &self.color.0,
            &self.normal.0,
            &self.rough_ao_metal.0,
            &self.material_file,
        ]
    }
}

/// Puts `material` into the project at `folder`, keeping whatever is
/// already at its paths (a material file the user changed stays theirs).
/// Gives whether it wrote anything.
pub(crate) fn install(folder: &Path, material: &BuiltInMaterial) -> io::Result<bool> {
    install_as(folder, material, &material.file())
}

/// [`install`], writing `file` as its material file (its own
/// [`BuiltInMaterial::file`] with something changed, such as how often
/// its maps repeat).
pub(crate) fn install_as(
    folder: &Path,
    material: &BuiltInMaterial,
    file: &MaterialFile,
) -> io::Result<bool> {
    let mut wrote = false;
    let mut write_new = |path: &str, contents: &[u8]| -> io::Result<()> {
        let file = folder.join(path);
        if file.exists() {
            return Ok(());
        }
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(file, contents)?;
        super::project_materials::wrote(path);
        wrote = true;
        Ok(())
    };
    for (path, bytes) in [&material.color, &material.normal, &material.rough_ao_metal] {
        write_new(path, bytes)?;
    }
    write_new(&material.material_file, material_json(file).as_bytes())?;
    Ok(wrote)
}

/// The editor's own material whose project file is `path` (an
/// architectural material, a wall finish or a roof covering), and its
/// material file as setting it writes it.
pub(crate) fn editor_material(path: &str) -> Option<(BuiltInMaterial, MaterialFile)> {
    if let Some(entry) = super::architectural_materials::of_file(path) {
        return Some((entry.built_in(), entry.file()));
    }
    if let Some(canvas) = super::awning_canvas::built_in(path) {
        return Some(canvas);
    }
    let finishes = axcenity_procedural::floor_plan::WallFinish::ALL
        .into_iter()
        .filter_map(super::wall_finishes::built_in);
    let coverings = axcenity_procedural::floor_plan::RoofCovering::ALL
        .into_iter()
        .filter_map(super::roof_coverings::built_in);
    finishes
        .chain(coverings)
        .find(|material| material.material_file == path)
        .map(|material| {
            let file = material.file();
            (material, file)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder taken away when the test ends.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sample() -> BuiltInMaterial {
        BuiltInMaterial {
            material_file: "assets/materials/test/Thing.material.json".into(),
            color: ("assets/textures/test/thing_color.jpg".into(), b"c"),
            normal: ("assets/textures/test/thing_normal.jpg".into(), b"n"),
            rough_ao_metal: ("assets/textures/test/thing_rough_ao.jpg".into(), b"r"),
            normal_strength: 1.0,
            tint: [1.0; 3],
        }
    }

    #[test]
    fn installing_writes_the_maps_and_a_file_naming_them_once() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-built-in-materials-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let folder = Folder(folder);
        let material = sample();
        assert!(install(folder.path(), &material).unwrap());
        for path in material.paths() {
            assert!(folder.path().join(path).exists(), "{path}");
        }
        let text = std::fs::read_to_string(folder.path().join(&material.material_file)).unwrap();
        let file = axcenity_assets::parse_material(&text).unwrap();
        assert_eq!(file.maps.roughness.unwrap().channel, Some(Channel::Red));
        assert_eq!(file.maps.metalness.unwrap().channel, Some(Channel::Blue));
        // A second install leaves what's there, even when it was changed.
        std::fs::write(folder.path().join(&material.material_file), "{}").unwrap();
        assert!(!install(folder.path(), &material).unwrap());
        let kept = std::fs::read_to_string(folder.path().join(&material.material_file)).unwrap();
        assert_eq!(kept, "{}");
    }
}
