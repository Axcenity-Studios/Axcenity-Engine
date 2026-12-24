//! Roads, paths and trails in the editor: the Draw Road tool (World ▸
//! Terrain ▸ Road), the presets a TerrainPath can be set up as in one
//! click (Road, Street, Concrete Path, Footpath, Trail; its Properties and
//! the tool), and the asphalt material a road's surface is drawn with.
//!
//! A drawn road is a Spline through the clicked points, a TerrainPath in
//! it set up as the tool's preset, and the ground shaped and painted
//! under it (Apply), all as one undo step. What the road lays on the
//! ground is made by `procedural::roads`, on every device.

use std::path::Path;

use axcenity_core::Vector3;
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
const ASPHALT_MAPS: [(&str, &[u8]); 3] = [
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

/// The asphalt's material file in a project.
pub(crate) const ASPHALT_MATERIAL: &str = "assets/materials/Asphalt.material.json";

/// The asphalt material file: the photographs' maps, repeating every 6
/// units (the photo's 2.1 m) on a road's texture coordinates (8 units a
/// copy), its repeats hidden.
fn asphalt_material() -> axcenity_assets::MaterialFile {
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
            color: Some(map(ASPHALT_MAPS[0].0, None)),
            normal: Some(map(ASPHALT_MAPS[1].0, None)),
            roughness: Some(map(ASPHALT_MAPS[2].0, Some(Channel::Red))),
            occlusion: Some(map(ASPHALT_MAPS[2].0, Some(Channel::Green))),
            ..MaterialMaps::default()
        },
        tiling: Some([8.0 / 6.0, 8.0 / 6.0]),
        hide_repeats: Some(0.6),
        ..MaterialFile::default()
    }
}

/// Writes the asphalt's maps and material file into the project in
/// `folder` where they aren't there (a project's own edit is kept).
fn write_asphalt(folder: &Path) -> std::io::Result<()> {
    for (file, bytes) in ASPHALT_MAPS {
        let path = folder.join(file);
        if !path.exists() {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, bytes)?;
        }
    }
    let path = folder.join(ASPHALT_MATERIAL);
    if !path.exists() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, axcenity_assets::material_json(&asphalt_material()))?;
    }
    Ok(())
}

/// `preset`'s name in the editor's language.
pub(crate) fn preset_label(preset: PathPreset) -> &'static str {
    match preset {
        PathPreset::Road => tr("Road"),
        PathPreset::Street => tr("Street"),
        PathPreset::GravelRoad => tr("Gravel Road"),
        PathPreset::DirtRoad => tr("Dirt Road"),
        PathPreset::ConcretePath => tr("Concrete Path"),
        PathPreset::Footpath => tr("Footpath"),
        PathPreset::Trail => tr("Trail"),
    }
}

/// What `preset` lays, for its button's tip, in English (shown through
/// `tr`).
pub(crate) fn preset_hint(preset: PathPreset) -> &'static str {
    match preset {
        PathPreset::Road => tr_key(
            "A country road: asphalt with a dashed centre line, white edge lines and gravel \
             shoulders.",
        ),
        PathPreset::Street => tr_key(
            "A town street: asphalt with a double centre line, curbs with gutters and a \
             sidewalk on each side.",
        ),
        PathPreset::GravelRoad => tr_key(
            "An unpaved gravel road wide enough for a car, with no markings: a back road, a \
             drive or an alley.",
        ),
        PathPreset::DirtRoad => tr_key(
            "An unpaved dirt road wide enough for a car, with no markings and worn a little in \
             the middle: a farm track or a lane.",
        ),
        PathPreset::ConcretePath => tr_key("A concrete path, for parks and yards."),
        PathPreset::Footpath => tr_key("A gravel footpath painted into the ground."),
        PathPreset::Trail => tr_key(
            "A worn dirt trail that dips in the middle, with plants growing close to its edges.",
        ),
    }
}

impl EditorApp {
    /// The asphalt material file's path in the open project, written
    /// there the first time. `None` without a project (the road is then
    /// drawn in the built-in look, dark concrete).
    fn asphalt_variant(&mut self) -> Option<String> {
        let folder = self.project.as_ref()?.folder.clone();
        match write_asphalt(&folder) {
            Ok(()) => {
                // Read again, in case it was asked for before it was there.
                self.assets.forget(ASPHALT_MATERIAL);
                Some(ASPHALT_MATERIAL.to_owned())
            }
            Err(error) => {
                self.output.warning(format!(
                    "The asphalt material couldn't be written: {error}."
                ));
                None
            }
        }
    }

    /// Sets the TerrainPath `path` up as `preset` in `world` (no undo step):
    /// its settings, the asphalt material, and the ground layers it paints
    /// added to each terrain that hasn't got them.
    fn set_up_path(&mut self, path: InstanceId, preset: PathPreset) {
        for (name, value) in preset.properties() {
            let _ = self.world.set_property(path, name, value);
        }
        let variant = if preset.asphalt() {
            self.asphalt_variant().unwrap_or_default()
        } else {
            String::new()
        };
        let _ = self
            .world
            .set_property(path, "SurfaceMaterialVariant", Value::String(variant));
        self.add_path_layers(preset);
    }

    /// Adds the ground layers `preset` paints (Dirt, Gravel) to every
    /// terrain in the Workspace that hasn't got a layer of that name.
    fn add_path_layers(&mut self, preset: PathPreset) {
        let folder = self.project.as_ref().map(|project| project.folder.clone());
        for wanted in preset.layers() {
            let layer_preset = match *wanted {
                "Dirt" => crate::terrain_studio::DIRT,
                "Gravel" => crate::terrain_studio::GRAVEL,
                _ => continue,
            };
            for (terrain, _) in self.terrains() {
                let layers = axcenity_terrain::materials::layers(&self.world, terrain);
                let has = layers
                    .iter()
                    .any(|&layer| self.world.get(layer).is_some_and(|l| l.name() == *wanted));
                if has || layers.len() >= axcenity_core::MAX_TERRAIN_LAYERS {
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
        self.set_up_path(path, preset);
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
        self.viewport.road_tool.stop();
        if self.road_tool == Some(preset) {
            self.road_tool = None;
            return;
        }
        self.put_left_button_tools_away();
        self.road_tool = Some(preset);
        if self.road_options.kind != preset {
            self.road_options = super::road_panel::RoadOptions::of(preset);
        }
        if !self.layout.is_open(Pane::Roads) {
            self.layout.open(Pane::Roads);
        }
        self.output.info(tr_args(
            "Draw {kind}: click points on the ground, then press Enter or double-click the last \
             one. Turns snap to whole angles (Shift draws freely); type a length for an exact \
             leg. Backspace takes a point back, Esc stops.",
            &[("kind", &preset_label(preset))],
        ));
    }

    /// What the Draw Road tool did in the viewport.
    pub(super) fn road_action(&mut self, action: RoadAction) {
        match action {
            RoadAction::Stop => {
                self.road_tool = None;
                self.viewport.road_tool.stop();
            }
            RoadAction::Finish(points) => {
                if let Some(preset) = self.road_tool {
                    self.draw_road(preset, &points);
                }
            }
            RoadAction::Grid(lines) => {
                if let Some(preset) = self.road_tool {
                    self.draw_road_grid(preset, &lines);
                }
            }
        }
    }

    /// A road set up as `preset` through `points`: a Spline, its points and
    /// a TerrainPath, with the ground shaped and painted under it, as one
    /// undo step. Selects the road.
    pub(super) fn draw_road(&mut self, preset: PathPreset, points: &[Vec3]) -> Option<InstanceId> {
        if self.playing() || points.len() < 2 {
            return None;
        }
        let before = self.world.clone();
        let (path, spline_name, shaped) = self.lay_road(preset, points, false, true)?;
        self.history
            .record_world(&mut self.world, format!("Draw {}", preset.name()), before);
        self.generate_frame();
        self.select_from_viewport(Some(path));
        let length: f32 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        let length = axcenity_editor_kit::lengths::text(f64::from(length));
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
    fn lay_road(
        &mut self,
        preset: PathPreset,
        points: &[Vec3],
        closed: bool,
        ramps: bool,
    ) -> Option<(InstanceId, String, bool)> {
        let workspace = self.world.workspace();
        let spline = self.world.create(ClassName::Spline).ok()?;
        let spline_name = tree::unique_name(&self.world, workspace, preset.name());
        let _ = self.world.set_name(spline, spline_name.clone());
        if closed {
            let _ = self.world.set_property(spline, "Closed", Value::Bool(true));
        }
        // Off the ground, raised (or lowered) as the Roads panel says,
        // ramping at its ends; each point off the ground is held up so.
        let lift = self.road_draw.lift(preset);
        let points = match lift {
            Some((height, ramp)) => {
                crate::viewport::road_draw::lifted(points, height, ramp.filter(|_| ramps), closed)
            }
            None => points.iter().map(|&p| (p, 0.0)).collect(),
        };
        for (point, share) in points {
            let tidy = |v: f32| (v * 1000.0).round() / 1000.0 + 0.0;
            let at = Vector3::new(tidy(point.x), tidy(point.y), tidy(point.z));
            let id = super::splines::new_point(&mut self.world, spline, at);
            if share > 0.0 {
                let elevation = self.road_draw.elevation;
                let _ = self.world.set_property(
                    id,
                    "Elevation",
                    Value::EnumItem(axcenity_core::EnumItem {
                        enum_name: "RoadElevation".to_owned(),
                        item: elevation.name().to_owned(),
                    }),
                );
            }
            let _ = self.world.set_parent(id, Some(spline));
        }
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
        }
        // What holds it up off the ground: its bridges' or tunnels' kind.
        if lift.is_some() {
            for (name, value) in self.road_draw.structure_properties() {
                let _ = self.world.set_property(path, name, value);
            }
        }
        let shaped = PathSettings::of(self.world.get(path)?)
            .map(|settings| self.apply_path_to_terrains(path, &settings, &spline_name))
            .is_some_and(|applied| applied.samples > 0);
        Some((path, spline_name, shaped))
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
                if project.join(texture).is_file() {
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
