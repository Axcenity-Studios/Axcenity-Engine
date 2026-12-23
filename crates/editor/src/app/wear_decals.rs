//! Insert ▸ Decals: the built-in wear decals (cracks, a patched pothole,
//! worn lane paint, tyre marks, an oil stain, curb gravel and leaves, a
//! dirt trail; `procedural::wear_decals` names them) and a "Road Wear"
//! scatter palette of them.
//!
//! Their maps are baked into the editor (`assets/decals/README.md`) and
//! written into the project's `assets/decals/` the first time one is
//! used, so the project carries its own copy and a built game finds them.
//! A file already there is kept, so a project can paint over its own.

use std::path::Path;

use axcenity_core::{InstanceId, Value, Vector3};
use axcenity_procedural::orientation_from_rotation;
use axcenity_procedural::wear_decals::WearDecal;
use axcenity_project::{ScatterDecal, ScatterPalette};
use axcenity_render::glam::{Mat3, Quat, Vec3};

use crate::app::EditorApp;
use crate::scatter_pane::{PaletteEntry, unique_name};
use crate::tree::Insertable;

/// The wear decals' maps (`assets/decals/README.md`), by file name.
macro_rules! wear_decal_maps {
    ($($name:literal),*) => {
        [$(
            (concat!($name, "_color.png"),
             include_bytes!(concat!("../../../../assets/decals/", $name, "_color.png")).as_slice()),
            (concat!($name, "_normal.jpg"),
             include_bytes!(concat!("../../../../assets/decals/", $name, "_normal.jpg")).as_slice()),
            (concat!($name, "_roughness.jpg"),
             include_bytes!(concat!("../../../../assets/decals/", $name, "_roughness.jpg")).as_slice()),
            (concat!($name, "_height.jpg"),
             include_bytes!(concat!("../../../../assets/decals/", $name, "_height.jpg")).as_slice()),
        )*]
    };
}
const WEAR_DECAL_MAPS: [(&str, &[u8]); 36] = wear_decal_maps!(
    "AsphaltCracks",
    "ConcreteCracks",
    "PatchedPothole",
    "WornLanePaint",
    "TireMarks",
    "OilStain",
    "CurbGravel",
    "CurbLeaves",
    "DirtTrail"
);

/// The icon beside `decal` in Insert ▸ Decals.
pub(crate) fn icon(decal: WearDecal) -> &'static str {
    use crate::theme::icons;
    match decal {
        WearDecal::AsphaltCracks | WearDecal::ConcreteCracks => icons::LIGHTNING,
        WearDecal::PatchedPothole => icons::BANDAIDS,
        WearDecal::WornLanePaint | WearDecal::WornYellowLine => icons::ROAD_HORIZON,
        WearDecal::TireMarks => icons::TIRE,
        WearDecal::OilStain => icons::DROP,
        WearDecal::CurbGravel => icons::GRAINS,
        WearDecal::CurbLeaves => icons::LEAF,
        WearDecal::DirtTrail => icons::FOOTPRINTS,
    }
}

/// The name the Road Wear scatter palette starts with.
pub(crate) const ROAD_WEAR_PALETTE: &str = "Road Wear";

/// Writes `decal`'s four maps into `project` where they're missing.
pub(crate) fn write_wear_decal_files(project: &Path, decal: WearDecal) -> Result<(), String> {
    for path in decal.files().all() {
        let file = project.join(path);
        if file.is_file() {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        let Some((_, bytes)) = WEAR_DECAL_MAPS.iter().find(|(known, _)| *known == name) else {
            return Err(format!("the editor has no map named {name}"));
        };
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)
                .map_err(|err| format!("{}: {err}", folder.display()))?;
        }
        std::fs::write(&file, bytes).map_err(|err| format!("{}: {err}", file.display()))?;
    }
    Ok(())
}

/// The `Orientation` of `decal` lying on a surface facing `normal`, seen
/// by a camera looking along `forward`: its picture faces up off the
/// surface, and its width runs the way the camera looks for lines, tracks
/// and trails, across the view for the rest. A curb's gravel or leaves
/// lies across the view with its top edge (the box's +Y) away from the
/// camera, against the curb it looks at.
pub(crate) fn lying_orientation(normal: Vec3, forward: Vec3, decal: WearDecal) -> Vector3 {
    let normal = normal.normalize_or(Vec3::Y);
    // The way the camera looks, flattened onto the surface.
    let along = (forward - normal * forward.dot(normal))
        .try_normalize()
        .unwrap_or_else(|| normal.any_orthonormal_vector());
    let right = along.cross(normal);
    // A decal's picture faces its -Z (the box's front), and the picture's
    // right-hand side is its -X (seen from the front, +X is on the left).
    let x = if decal.runs_along() && !decal.against_curb() {
        along
    } else {
        -right
    };
    let z = -normal;
    let y = z.cross(x);
    orientation_from_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
}

/// The wear decals the Road Wear palette scatters, each with its weight:
/// mostly cracks, now and then a pothole patch, a tyre mark or a stain.
const ROAD_WEAR: [(WearDecal, f32); 5] = [
    (WearDecal::AsphaltCracks, 3.0),
    (WearDecal::PatchedPothole, 1.0),
    (WearDecal::TireMarks, 1.0),
    (WearDecal::OilStain, 1.5),
    (WearDecal::DirtTrail, 0.5),
];

/// A "Road Wear" scatter palette named `name`, its decals' maps written
/// into `project` first.
pub(crate) fn road_wear_palette(project: &Path, name: &str) -> Result<ScatterPalette, String> {
    let mut decals = Vec::new();
    for (decal, weight) in ROAD_WEAR {
        write_wear_decal_files(project, decal)?;
        let [width, height] = decal.size();
        let longer = width.max(height);
        decals.push(ScatterDecal {
            weight,
            // From 80% to 120% of its real size.
            min_size: longer * 0.8,
            max_size: longer * 1.2,
            aspect: width / height,
            min_opacity: 0.7,
            max_opacity: 1.0,
            // Tracks keep roughly to the way the road was painted.
            rotation: if decal.runs_along() { 30.0 } else { 360.0 },
            ..ScatterDecal::new(&decal.files().color)
        });
    }
    Ok(ScatterPalette {
        // About one every 25 square units, kept apart.
        decal_density: 4.0,
        decal_spacing: 2.0,
        decals,
        ..ScatterPalette::new(name)
    })
}

/// The surface maps and `Depth` a scattered decal of the picture at
/// `texture` takes, when it's one of the wear decals' pictures: its maps,
/// and its depth for `longer` units along its longer side.
pub(crate) fn scattered_surface(texture: &str, longer: f32) -> Vec<(&'static str, Value)> {
    let Some(decal) = WearDecal::from_picture(texture) else {
        return Vec::new();
    };
    let [width, height] = decal.size();
    let scale = longer / width.max(height);
    decal
        .properties(scale)
        .into_iter()
        .filter(|(name, _)| matches!(*name, "NormalMap" | "RoughnessMap" | "HeightMap" | "Depth"))
        .collect()
}

impl EditorApp {
    /// Inserts `decal` as a ProjectedDecal lying on what the middle of the
    /// view looks at (its maps written into the project first).
    pub(in crate::app) fn insert_wear_decal(&mut self, decal: WearDecal, near: Option<InstanceId>) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output.warning(
                "A wear decal's pictures are written into the project: save the project first, \
                 then insert it again.",
            );
            return;
        };
        if let Err(err) = write_wear_decal_files(&project, decal) {
            self.output.error(format!(
                "Could not write the {}'s pictures: {err}",
                decal.label()
            ));
            return;
        }
        let spot = self.viewport.spawn_spot(&self.world);
        let camera = self.viewport.render_camera();
        let normal = if spot.floating { Vec3::Y } else { spot.normal };
        let mut properties = decal.properties(1.0);
        properties.push((
            "Position",
            Value::Vector3(Vector3::new(spot.point.x, spot.point.y, spot.point.z)),
        ));
        properties.push((
            "Orientation",
            Value::Vector3(lying_orientation(
                normal,
                camera.look_at - camera.position,
                decal,
            )),
        ));
        self.insert_named(Insertable::ProjectedDecal, near, decal.name(), properties);
    }

    /// Makes a "Road Wear" scatter palette of the wear decals and shows it
    /// in the Scatter panel, ready for its Paint decals brush.
    pub(in crate::app) fn new_road_wear_palette(&mut self) {
        let Some(project) = self.project.as_ref().map(|project| project.folder.clone()) else {
            self.output
                .warning("A palette is saved in the project: save the project first.");
            return;
        };
        self.refresh_scatter_palettes();
        self.save_scatter_palette();
        let name = unique_name(&self.scatter.palettes, ROAD_WEAR_PALETTE, None);
        let palette = match road_wear_palette(&project, &name) {
            Ok(palette) => palette,
            Err(err) => {
                self.output
                    .error(format!("Could not write the wear decals' pictures: {err}"));
                return;
            }
        };
        self.output.info(format!(
            "Made the palette `{name}`. Paint it onto the terrain with the Scatter panel's Paint \
             decals brush."
        ));
        // A project with no palettes yet shows one empty, unsaved one: the
        // new palette takes its place.
        if self.scatter.palettes.len() == 1
            && self.scatter.palettes[0].file.is_none()
            && self.scatter.palettes[0].palette.items.is_empty()
            && self.scatter.palettes[0].palette.decals.is_empty()
        {
            self.scatter.palettes.clear();
        }
        self.scatter.palettes.push(PaletteEntry {
            file: None,
            palette,
        });
        self.scatter.current = self.scatter.palettes.len() - 1;
        self.scatter.dirty = true;
        self.save_scatter_palette();
        self.open_scatter();
    }
}

#[cfg(test)]
mod tests {
    use axcenity_procedural::wear_decals::WEAR_DECAL_FOLDER;

    use super::*;

    /// The rotation `Orientation` (degrees) stands for, as the engine reads it.
    fn rotation_of(orientation: Vector3) -> Mat3 {
        let degrees = Vec3::new(orientation.x, orientation.y, orientation.z);
        Mat3::from_quat(axcenity_procedural::rotation_from_orientation(degrees))
    }

    /// An empty folder of its own for one test.
    fn scratch(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-wear-decals-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn every_wear_decals_maps_are_baked_into_the_editor() {
        for decal in WearDecal::ALL {
            for path in decal.files().all() {
                let name = path.strip_prefix(&format!("{WEAR_DECAL_FOLDER}/")).unwrap();
                assert!(
                    WEAR_DECAL_MAPS.iter().any(|(known, _)| *known == name),
                    "{decal:?}: {path}"
                );
            }
        }
    }

    #[test]
    fn writing_a_wear_decal_keeps_a_map_the_project_already_has() {
        let project = scratch("keeps");
        let files = WearDecal::OilStain.files();
        let own = project.join(&files.normal);
        std::fs::create_dir_all(own.parent().unwrap()).unwrap();
        std::fs::write(&own, b"mine").unwrap();
        write_wear_decal_files(&project, WearDecal::OilStain).unwrap();
        assert_eq!(std::fs::read(&own).unwrap(), b"mine");
        for path in files.all() {
            assert!(project.join(path).is_file(), "{path}");
        }
        let color = std::fs::read(project.join(&files.color)).unwrap();
        assert!(image::load_from_memory(&color).is_ok());
    }

    #[test]
    fn a_wear_decal_faces_up_off_the_ground_and_lines_run_the_way_you_look() {
        let forward = Vec3::new(0.0, -0.5, -1.0);
        let lane = rotation_of(lying_orientation(
            Vec3::Y,
            forward,
            WearDecal::WornLanePaint,
        ));
        // The box's front (-Z) is the ground's normal, its width (X) the
        // way the camera looks.
        assert!((-lane.z_axis).distance(Vec3::Y) < 1e-3, "{lane:?}");
        assert!(lane.x_axis.distance(Vec3::NEG_Z) < 1e-3, "{lane:?}");
        // Curb gravel lies across the view (the picture's right, -X, on
        // the camera's right), its top edge (+Y) away from the camera,
        // against the curb it looks at.
        let gravel = rotation_of(lying_orientation(Vec3::Y, forward, WearDecal::CurbGravel));
        assert!(gravel.x_axis.distance(Vec3::NEG_X) < 1e-3, "{gravel:?}");
        assert!(gravel.y_axis.distance(Vec3::NEG_Z) < 1e-3, "{gravel:?}");
        // Looking straight down still gives a decal lying flat.
        let down = rotation_of(lying_orientation(Vec3::Y, Vec3::NEG_Y, WearDecal::OilStain));
        assert!((-down.z_axis).distance(Vec3::Y) < 1e-3, "{down:?}");
    }

    #[test]
    fn the_road_wear_palette_scatters_wear_decals_at_their_real_size() {
        let project = scratch("palette");
        let palette = road_wear_palette(&project, ROAD_WEAR_PALETTE).unwrap();
        assert_eq!(palette.decals.len(), ROAD_WEAR.len());
        for (entry, (decal, _)) in palette.decals.iter().zip(ROAD_WEAR) {
            assert!(project.join(&entry.texture).is_file());
            let [width, height] = decal.size();
            assert!(entry.min_size < width.max(height) && width.max(height) < entry.max_size);
            assert!((entry.aspect - width / height).abs() < 1e-4);
        }
        assert!(palette.decal_density > 0.0);
    }

    #[test]
    fn a_scattered_wear_decal_takes_its_maps_and_a_depth_for_its_size() {
        let cracks = WearDecal::AsphaltCracks;
        let [width, _] = cracks.size();
        let surface = scattered_surface(&cracks.files().color, width * 2.0);
        let value = |name: &str| {
            surface
                .iter()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(
            value("NormalMap"),
            Some(Value::String(cracks.files().normal))
        );
        let depth = value("Depth").and_then(|v| v.as_number()).unwrap() as f32;
        assert!((depth - cracks.depth() * 2.0).abs() < 1e-4);
        assert!(scattered_surface("assets/textures/stain.png", 3.0).is_empty());
    }
}
