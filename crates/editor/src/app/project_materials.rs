//! The built-in materials generated pieces are drawn in (a road's asphalt,
//! curbs, sidewalks and paint, its roadside steel, concrete and plastic, a
//! roof's covering, a wall's finish): written into the project, with their
//! maps, in the frame a piece first names one in its `MaterialVariant`,
//! right after the generators make it and before it's drawn. So a new road
//! never asks for a material file that isn't there yet (which said "Could
//! not load the material" once for each, then "Reloaded" once each when it
//! was written a moment later), and the Console says what was added in one
//! line.
//!
//! Every one of them is built into the editor, so nothing is ever
//! downloaded here or asked for.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use axcenity_core::{InstanceId, Value};
use axcenity_procedural::floor_plan::{RoofCovering, WallFinish};

use super::EditorApp;
use super::built_in_materials::{self, BuiltInMaterial};
use super::{
    awning_canvas, curtain_cloth, glass_finishes, roads, roadside_materials, roof_coverings,
    wall_finishes,
};
use axcenity_locale::tr;

/// What brings a material, for the Console's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tool {
    Roads,
    Roofs,
    Walls,
    Awnings,
    Glass,
    Curtains,
}

impl Tool {
    /// The Console's line for `count` of its materials added.
    fn added(self, count: usize) -> String {
        let template = match (self, count == 1) {
            (Tool::Roads, true) => tr("Added a material for roads to this project."),
            (Tool::Roads, false) => tr("Added {count} materials for roads to this project."),
            (Tool::Roofs, true) => tr("Added a roof covering to this project."),
            (Tool::Roofs, false) => tr("Added {count} roof coverings to this project."),
            (Tool::Walls, true) => tr("Added a wall finish to this project."),
            (Tool::Walls, false) => tr("Added {count} wall finishes to this project."),
            (Tool::Awnings, _) => tr("Added the awning canvas to this project."),
            (Tool::Glass, _) => tr("Added leaded and stained glass to this project."),
            (Tool::Curtains, _) => tr("Added the curtain cloth to this project."),
        };
        axcenity_locale::fill(template, &[("count", &count.to_string())])
    }
}

/// How a built-in material is written.
enum Source {
    BuiltIn(BuiltInMaterial),
    /// A built-in material written with a file of its own.
    BuiltInAs(BuiltInMaterial, Box<axcenity_assets::MaterialFile>),
    Photographed(Box<roads::Photographed>),
}

/// The built-in material whose file is `file`, and what brings it.
fn source(file: &str) -> Option<(Source, Tool)> {
    if let Some(material) = roadside_materials::built_in(file) {
        return Some((Source::BuiltIn(material), Tool::Roads));
    }
    if let Some((material, own)) = awning_canvas::built_in(file) {
        return Some((Source::BuiltInAs(material, Box::new(own)), Tool::Awnings));
    }
    if let Some((material, own)) = curtain_cloth::built_in(file) {
        return Some((Source::BuiltInAs(material, Box::new(own)), Tool::Curtains));
    }
    if let Some((material, own)) = glass_finishes::built_in(file) {
        return Some((Source::BuiltInAs(material, Box::new(own)), Tool::Glass));
    }
    if let Some(photographed) = roads::built_in(file) {
        return Some((Source::Photographed(Box::new(photographed)), Tool::Roads));
    }
    if let Some(material) = RoofCovering::ALL
        .into_iter()
        .find(|covering| covering.material_file().as_deref() == Some(file))
        .and_then(roof_coverings::built_in)
    {
        return Some((Source::BuiltIn(material), Tool::Roofs));
    }
    WallFinish::ALL
        .into_iter()
        .find(|finish| finish.material_file().as_deref() == Some(file))
        .and_then(wall_finishes::built_in)
        .map(|material| (Source::BuiltIn(material), Tool::Walls))
}

/// Writes `source` into the project at `folder`, keeping what's there;
/// gives the project paths it covers.
fn write(folder: &Path, source: &Source) -> std::io::Result<Vec<String>> {
    match source {
        Source::BuiltIn(material) => {
            built_in_materials::install(folder, material)?;
            Ok(material.paths().map(str::to_owned).to_vec())
        }
        Source::BuiltInAs(material, file) => {
            built_in_materials::install_as(folder, material, file)?;
            Ok(material.paths().map(str::to_owned).to_vec())
        }
        Source::Photographed(photographed) => {
            let (maps, file, material) = &**photographed;
            roads::write_photographed(folder, maps, file, material)?;
            Ok(maps
                .iter()
                .map(|(path, _)| (*path).to_owned())
                .chain([(*file).to_owned()])
                .collect())
        }
    }
}

/// Writes the built-in material whose file is `file` into `folder` (a
/// project, or a preview's own folder), keeping what's there; gives the
/// paths it covers, or `None` if `file` isn't built in.
pub(super) fn write_built_in(folder: &Path, file: &str) -> Option<std::io::Result<Vec<String>>> {
    let (source, _) = source(file)?;
    Some(write(folder, &source))
}

/// Writes into the project at `folder` each built-in material that
/// `root` or what's under it in `world` names and the project lacks (a
/// ghost's throwaway world, which the edit world's watch doesn't see),
/// forgetting `assets`' tries at them.
pub(super) fn write_named(
    folder: &Path,
    world: &axcenity_core::World,
    root: InstanceId,
    assets: &axcenity_assets::Assets,
) {
    let mut files: Vec<String> = Vec::new();
    for id in std::iter::once(root).chain(world.descendants(root)) {
        let file = world
            .get(id)
            .and_then(|instance| instance.property("MaterialVariant"))
            .and_then(Value::as_str)
            .filter(|file| !file.is_empty());
        if let Some(file) = file
            && !files.iter().any(|f| f == file)
        {
            files.push(file.to_owned());
        }
    }
    for file in files {
        if folder.join(&file).exists() {
            continue;
        }
        if let Some(Ok(paths)) = write_built_in(folder, &file) {
            for path in &paths {
                assets.forget(path);
            }
        } else if let Some(Ok(())) = super::roads::write_bridge_look(folder, &file) {
            assets.forget(&file);
        }
    }
}

/// Where the editor is in the edit world: its project, the
/// [`revision_version`](axcenity_core::World::revision_version) last
/// looked at, and the material files already there or written.
struct Seen {
    folder: PathBuf,
    version: Option<u64>,
    known: HashSet<String>,
}

static SEEN: Mutex<Option<Seen>> = Mutex::new(None);

/// The project files the editor itself wrote that the file watcher hasn't
/// reported yet, so it doesn't say "Reloaded" for them.
static OWN_WRITES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Notes that the editor wrote the project file `path` itself.
pub(crate) fn wrote(path: &str) {
    let mut own = OWN_WRITES.lock().unwrap_or_else(|p| p.into_inner());
    if !own.iter().any(|p| p == path) {
        own.push(path.to_owned());
    }
}

/// Whether the changed project file `path` is one the editor wrote itself
/// (forgotten once asked).
pub(crate) fn was_own_write(path: &str) -> bool {
    let mut own = OWN_WRITES.lock().unwrap_or_else(|p| p.into_inner());
    let found = own.iter().position(|p| p == path);
    if let Some(at) = found {
        own.swap_remove(at);
    }
    found.is_some()
}

impl EditorApp {
    /// Writes into the project every built-in material a piece changed
    /// since the last call names that isn't there yet (all of them the
    /// first time, or after the world was replaced, as by Undo), and says
    /// in one line a tool what it added. Run right after the generators.
    pub(super) fn install_generated_materials(&mut self) {
        let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) else {
            return;
        };
        let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
        if seen.as_ref().is_none_or(|seen| seen.folder != folder) {
            *seen = Some(Seen {
                folder: folder.clone(),
                version: None,
                known: HashSet::new(),
            });
        }
        let Some(seen) = seen.as_mut() else {
            return;
        };
        let changed: Vec<InstanceId> = match seen
            .version
            .and_then(|version| self.world.revised_since(version))
        {
            Some(changed) => changed.collect(),
            None => self.world.descendants(self.world.root()),
        };
        seen.version = Some(self.world.revision_version());
        let mut wanted: Vec<String> = Vec::new();
        for id in changed {
            let variant = self
                .world
                .get(id)
                .and_then(|instance| instance.property("MaterialVariant"))
                .and_then(Value::as_str)
                .filter(|file| !file.is_empty());
            if let Some(file) = variant
                && !seen.known.contains(file)
                && !wanted.iter().any(|w| w == file)
            {
                wanted.push(file.to_owned());
            }
        }
        let mut added: Vec<Tool> = Vec::new();
        for file in wanted {
            // Looked for once, whether it's built in or not.
            seen.known.insert(file.clone());
            if folder.join(&file).exists() {
                continue;
            }
            let Some((source, tool)) = source(&file) else {
                continue;
            };
            match write(&folder, &source) {
                Ok(paths) => {
                    for path in &paths {
                        self.assets.forget(path);
                    }
                    added.push(tool);
                }
                Err(error) => self.output.warning(axcenity_locale::fill(
                    tr("The material {file} couldn't be added to the project: {error}."),
                    &[("file", &file), ("error", &error.to_string())],
                )),
            }
        }
        for tool in [
            Tool::Roads,
            Tool::Roofs,
            Tool::Walls,
            Tool::Awnings,
            Tool::Curtains,
        ] {
            let count = added.iter().filter(|&&t| t == tool).count();
            if count > 0 {
                self.output.info(tool.added(count));
            }
        }
        if !added.is_empty() {
            self.asset_browser.refresh();
        }
    }
}

#[cfg(test)]
mod tests {
    use axcenity_core::Value;
    use axcenity_core::spline::Elevation;
    use axcenity_procedural::PathPreset;
    use axcenity_procedural::bikeways::BikeLane;
    use axcenity_procedural::road_props::{Barrier, Gantries, Lights, Mileposts, Poles};
    use axcenity_procedural::streetscape::VergeSurface;
    use axcenity_procedural::structures::{BridgeKind, TunnelKind};
    use axcenity_render::glam::Vec3;

    use crate::app::EditorApp;
    use crate::output::OutputKind;

    /// In a new project, a plain road and then, a moment later, a road set
    /// up by `set` (as Paul drew a guardrailed one, 2026-12-25): neither
    /// asks for a material file that isn't there when it's drawn, and the
    /// Console has no error.
    fn draws_cleanly(name: &str, preset: PathPreset, set: impl FnOnce(&mut EditorApp)) {
        let folder = super::super::tests::copy_of_example("part", &format!("first-road-{name}"));
        let mut app = EditorApp::new(Some(&folder));
        app.toggle_road_tool(PathPreset::Road);
        let plain = [Vec3::new(-80.0, 0.5, -60.0), Vec3::new(80.0, 0.5, -60.0)];
        app.draw_road(PathPreset::Road, &plain).unwrap();
        app.toggle_road_tool(preset);
        set(&mut app);
        let points = [
            Vec3::new(-90.0, 0.5, 40.0),
            Vec3::new(0.0, 0.5, 40.0),
            Vec3::new(90.0, 0.5, 70.0),
        ];
        let path = app.draw_road(preset, &points).unwrap();
        app.generate_frame();
        // What drawing the frame asks for: every part's material file.
        let spline = app.world.get(path).unwrap().parent().unwrap();
        let mut files = Vec::new();
        for id in app.world.descendants(spline) {
            let file = app
                .world
                .get(id)
                .and_then(|part| part.property("MaterialVariant"))
                .and_then(axcenity_core::Value::as_str)
                .filter(|file| !file.is_empty())
                .map(str::to_owned);
            if let Some(file) = file {
                assert!(app.assets.material(&file).is_some(), "{name}: {file}");
                files.push(file);
            }
        }
        let camera = axcenity_render::Camera {
            position: Vec3::new(0.0, 30.0, -20.0),
            look_at: Vec3::new(0.0, 0.0, 40.0),
            fov_y_degrees: 70.0,
        };
        axcenity_scene::build_draw_list(&app.world, &app.assets, camera);
        let errors = app.assets.take_errors();
        assert!(errors.is_empty(), "{name}: {errors:?}");
        let console: Vec<&str> = app
            .output
            .lines()
            .iter()
            .filter(|line| line.kind == OutputKind::Error)
            .map(|line| line.text.as_str())
            .collect();
        assert!(console.is_empty(), "{name}: {console:?}");
        // Each tool's materials are said in one line.
        let added = app
            .output
            .lines()
            .iter()
            .filter(|line| line.text.starts_with("Added "))
            .count();
        assert!(added <= 2, "{name}: {:?}", app.output.lines());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_first_road_of_every_kind_finds_its_materials_when_its_drawn() {
        for preset in PathPreset::ALL {
            draws_cleanly(preset.name(), preset, |_| {});
        }
        draws_cleanly("street-dressed", PathPreset::Street, |app| {
            app.road_options.sidewalk = 5.0;
            app.road_options.verge = 4.0;
            app.road_options.verge_surface = VergeSurface::Pavers;
            app.road_options.tree_grates = 28.0;
            app.road_options.bike_lanes = BikeLane::Buffered;
            app.road_options.bike_lane_green = true;
        });
    }

    /// The ghost of a road being drawn is made in a throwaway world: the
    /// materials its pieces name go into the project before it's drawn
    /// (the first-jobs walk, 2026-12-29: drawing a first street said
    /// "Could not load the material" for its curb and sidewalk).
    #[test]
    fn a_ghosts_built_in_materials_go_into_the_project_before_its_drawn() {
        use axcenity_core::{ClassName, World};
        use axcenity_procedural::streetscape::{CURB_MATERIAL, SIDEWALK_MATERIAL};
        let folder = super::super::tests::copy_of_example("part", "ghost-materials");
        let mut world = World::new();
        let root = world.workspace();
        for file in [SIDEWALK_MATERIAL, CURB_MATERIAL] {
            let part = world.create(ClassName::Part).unwrap();
            world.set_parent(part, Some(root)).unwrap();
            world
                .set_property(part, "MaterialVariant", Value::String(file.to_owned()))
                .unwrap();
        }
        assert!(!folder.join(SIDEWALK_MATERIAL).exists());
        let assets = axcenity_assets::Assets::new(&folder);
        super::write_named(&folder, &world, root, &assets);
        assert!(folder.join(SIDEWALK_MATERIAL).exists());
        assert!(folder.join(CURB_MATERIAL).exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A bridge's photographed concrete and panels too: a ghost bridge
    /// over a street asked for them before any road had laid one (the
    /// second town block walk, 2026-12-30: three Console errors).
    #[test]
    fn a_ghost_bridges_materials_go_into_the_project_before_its_drawn() {
        use axcenity_core::{ClassName, World};
        use axcenity_procedural::structures::{
            BRIDGE_CONCRETE_MATERIAL, BRIDGE_PANEL_DARK_MATERIAL, BRIDGE_PANEL_GREY_MATERIAL,
        };
        let folder = super::super::tests::copy_of_example("part", "ghost-bridge-materials");
        let mut world = World::new();
        let root = world.workspace();
        let files = [
            BRIDGE_CONCRETE_MATERIAL,
            BRIDGE_PANEL_GREY_MATERIAL,
            BRIDGE_PANEL_DARK_MATERIAL,
        ];
        for file in files {
            let part = world.create(ClassName::MeshPart).unwrap();
            world.set_parent(part, Some(root)).unwrap();
            world
                .set_property(part, "MaterialVariant", Value::String(file.to_owned()))
                .unwrap();
            assert!(!folder.join(file).exists(), "{file}");
        }
        let assets = axcenity_assets::Assets::new(&folder);
        super::write_named(&folder, &world, root, &assets);
        for file in files {
            assert!(folder.join(file).exists(), "{file}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_footpath_or_trail_on_a_baseplate_shows_in_the_terrains_gravel_or_earth() {
        use axcenity_procedural::bare_paths::{
            DIRT_PATH_MATERIAL, GRAVEL_PATH_MATERIAL, PATH_GRAVEL_MATERIAL,
        };
        for (preset, file, maps) in [
            (PathPreset::Footpath, PATH_GRAVEL_MATERIAL, "path_gravel"),
            (PathPreset::GravelRoad, GRAVEL_PATH_MATERIAL, "gravel"),
            (PathPreset::Trail, DIRT_PATH_MATERIAL, "dirt"),
        ] {
            let folder =
                super::super::tests::copy_of_example("part", &format!("bare-{}", preset.name()));
            let mut app = EditorApp::new(Some(&folder));
            // Only its Block to draw on: no terrain to paint.
            for (terrain, _) in app.terrains() {
                let _ = app.world.set_parent(terrain, None);
            }
            let points = [Vec3::new(-30.0, 1.0, 0.0), Vec3::new(30.0, 1.0, 10.0)];
            let path = app.draw_road(preset, &points).unwrap();
            app.generate_frame();
            let strip = app
                .world
                .get(path)
                .unwrap()
                .children()
                .iter()
                .copied()
                .find(|&id| app.world.get(id).is_some_and(|c| c.name() == "Strip"))
                .expect("the path shows on the baseplate");
            let variant = app.world.get(strip).unwrap().property("MaterialVariant");
            assert_eq!(variant.and_then(axcenity_core::Value::as_str), Some(file));
            assert!(app.assets.material(file).is_some());
            // In the same maps a terrain's layer uses, one copy of each.
            for map in crate::terrain_studio::ground_texture_files(maps) {
                assert!(folder.join(&map).exists(), "{map}");
            }
        }
    }

    #[test]
    fn a_first_road_with_each_barrier_light_and_roadside_part_finds_its_materials() {
        for barrier in [
            Barrier::Guardrail,
            Barrier::ThrieBeam,
            Barrier::ConcreteBarrier,
            Barrier::FShape,
            Barrier::ConstantSlope,
            Barrier::Cable,
            Barrier::WaterFilled,
        ] {
            draws_cleanly(&format!("{barrier:?}"), PathPreset::Road, |app| {
                app.road_options.barrier = barrier;
            });
        }
        for lights in [Lights::Arm, Lights::Lantern, Lights::HighMast] {
            draws_cleanly(&format!("{lights:?}"), PathPreset::Road, |app| {
                app.road_options.lights = lights;
            });
        }
        for poles in [Poles::Wood, Poles::Concrete] {
            draws_cleanly(&format!("{poles:?}"), PathPreset::Road, |app| {
                app.road_options.poles = poles;
            });
        }
        draws_cleanly("roadside", PathPreset::Highway, |app| {
            app.road_options.gantries = Gantries::SignBridge;
            app.road_options.mileposts = Mileposts::Miles;
            app.road_options.median = true;
        });
    }

    #[test]
    fn a_first_bridge_or_tunnel_finds_its_materials() {
        for bridge in [
            BridgeKind::Girder,
            BridgeKind::Arch,
            BridgeKind::Truss,
            BridgeKind::Suspension,
        ] {
            draws_cleanly(&format!("{bridge:?}"), PathPreset::Road, |app| {
                app.road_draw.elevation = Elevation::Bridge;
                app.road_draw.height = 10.0;
                app.road_draw.bridge = bridge;
            });
        }
        for tunnel in [TunnelKind::Mountain, TunnelKind::Box] {
            draws_cleanly(&format!("{tunnel:?}"), PathPreset::Road, |app| {
                app.road_draw.elevation = Elevation::Tunnel;
                app.road_draw.tunnel = tunnel;
            });
        }
    }
}
