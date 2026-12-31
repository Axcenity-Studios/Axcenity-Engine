//! The Terrain Studio's side of the app: carrying out the panel's actions
//! as undo steps, brush strokes from the viewport, and the background jobs
//! (generating, eroding) whose results are previewed until applied. These
//! are methods of [`super::EditorApp`]; the panel is `terrain_studio.rs`.
//!
//! A stroke changes the world as it goes (so the viewport shows it at
//! once) and becomes one undo step when the button is let go: only the
//! chunks it touched are kept. Whole new landscapes (generating, erosion,
//! importing, resampling) are one step holding the landscape before and after.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axcenity_core::{
    MAX_TERRAIN_LAYERS, MAX_TERRAIN_SAMPLES, MIN_TERRAIN_SAMPLES, TerrainData, TextureChannel,
};
use axcenity_render::glam::{Vec2, Vec3};
use axcenity_terrain::Placement;
use axcenity_terrain::brush::{
    self, Brush, EditRecorder, Operation, SculptMode, Shape, StampImage, Stroke,
};
use axcenity_terrain::erosion::{self, HydraulicSettings, Scale};
use axcenity_terrain::files;
use axcenity_terrain::generate::{self, GeneratorSettings, Preset, Target};
use axcenity_terrain::job::{Job, JobPoll};
use axcenity_terrain::materials::{self, MaterialRules};

use super::*;
use crate::history::TerrainChange;
use crate::terrain_studio::{
    ActiveStroke, Combine, ErosionKind, GrassMode, JobResult, LayerPreset, Preview, RunningJob,
    StudioContext, TerrainAction, TerrainTool, layers_for,
};
use crate::viewport::{TerrainBrush, TerrainPointer};

mod biomes;
mod built_in;
pub(crate) use built_in::built_in_crown;
mod coast_rocks;
mod coasts;
mod disk;
pub(in crate::app) mod grading;
mod grass;
pub(super) use grass::refresh_old_grass_presets;
mod jobs;
mod layers;
mod mouths;
pub(super) mod plants;
mod rivers;
mod scatter;
mod strokes;
mod tiles;
mod water_edge;
mod grass_blades;
pub(in crate::app) mod water_looks;
mod world_presets;

pub(super) use built_in::TREE_VARIANTS;
pub(super) use world_presets::WorldPresets;

pub(super) use coasts::CoastView;
pub(super) use disk::terrain_revisions;
use disk::*;
pub(super) use grading::GradeView;
use layers::*;
pub(super) use layers::{ground_texture_bytes, new_layer, refresh_old_ground_textures};
pub(super) use mouths::MouthView;
pub(super) use rivers::RiverView;
pub(in crate::app) use strokes::stroke_active;
use strokes::*;

/// The share of its column's height the Place panel is given when the
/// Terrain Studio's "Plant a tree or bush" opens it over the studio.
const PLACE_ROOM: f32 = 0.6;

/// How long generator settings must stay still before a new preview is made.
const LIVE_PREVIEW_DELAY: f64 = 0.35;
/// Held still, a stroke stamps again this often (seconds).
const STROKE_REPEAT: f32 = 0.05;
/// How much `[` and `]` change the brush's size.
const BRUSH_STEP: f32 = 1.15;
/// Where stamp images picked from outside the project are copied to.
const STAMP_FOLDER: &str = "assets/terrain/stamps";

impl EditorApp {
    /// The Terrain panel.
    pub(super) fn terrain_pane(&mut self, ui: &mut egui::Ui) {
        let editing = self.project.is_some() && !self.playing();
        let time = ui.input(|input| input.time);
        // Only an open layer has texture pickers, so only then are the
        // project's textures (and their thumbnails) looked up.
        let textures = if self.terrain.open_layer.is_some() {
            self.asset_browser.textures(ui.ctx())
        } else {
            Vec::new()
        };
        let pictures = self.layer_pictures(ui.ctx());
        self.refresh_world_presets();
        let actions = self.terrain.show(
            ui,
            &StudioContext {
                world: &self.world,
                selected: self.selected,
                editing,
                time,
                textures: &textures,
                pictures: &pictures,
                world_presets: &self.world_presets.list,
                area_holds: self.remove_area_holds(),
            },
        );
        for action in actions {
            self.terrain_action(action);
        }
    }

    /// Thumbnails of every terrain layer's color map, and of all the open
    /// layer's maps, by path: what the studio's layer list and open layer
    /// show.
    fn layer_pictures(&mut self, ctx: &egui::Context) -> HashMap<String, egui::TextureHandle> {
        let mut paths = Vec::new();
        for terrain in crate::terrain_studio::terrains(&self.world) {
            for layer in axcenity_terrain::materials::layers(&self.world, terrain) {
                let open = self.terrain.open_layer == Some(layer);
                let Some(instance) = self.world.get(layer) else {
                    continue;
                };
                for (map, _) in crate::terrain_studio::LAYER_MAPS {
                    if (open || map == "ColorMap")
                        && let Some(path) = instance.property(map).and_then(Value::as_str)
                        && !path.is_empty()
                    {
                        paths.push(path.to_owned());
                    }
                }
            }
        }
        paths
            .into_iter()
            .filter_map(|path| Some((path.clone(), self.asset_browser.thumbnail(ctx, &path)?)))
            .collect()
    }

    /// Picks a terrain tool from outside the studio (universal search, the
    /// command palette) and shows the studio on its step.
    pub(super) fn pick_terrain_tool(&mut self, tool: TerrainTool) {
        self.terrain.pick(Some(tool));
        self.show_terrain_studio();
    }

    /// Shows the Terrain Studio: on its tab where someone docked one, else
    /// at the top of Properties, with its bar over the Scene View.
    pub(super) fn show_terrain_studio(&mut self) {
        if self.layout.is_open(Pane::Terrain) {
            self.layout.open(Pane::Terrain);
        } else {
            self.terrain.shown = true;
        }
    }

    /// Puts the Terrain Studio away: its tool down, its rows out of
    /// Properties and its bar off the Scene View (a docked tab stays).
    pub(super) fn hide_terrain_studio(&mut self) {
        self.cancel_fill_preview();
        self.terrain.pick(None);
        self.terrain.shown = false;
    }

    /// The Plants step's Select plants: the terrain tool down and the
    /// Select tool up, so a click in the Scene View picks a plant.
    pub(super) fn select_plants_mode(&mut self) {
        self.terrain.pick(None);
        self.tool = crate::gizmo::Tool::Select;
        self.viewport.box_mode = false;
        self.put_back_box_filter();
    }

    /// The Plants step's Remove an area: Box Select on, picking up only
    /// plants (the filter put back once that's done), so a box then
    /// Delete takes away the plants in it.
    pub(super) fn box_plants_mode(&mut self) {
        self.terrain.pick(None);
        self.tool = crate::gizmo::Tool::Select;
        self.viewport.box_mode = true;
        if self.terrain.plants_box.is_none() {
            self.terrain.plants_box = Some(self.viewport.box_filter.clone());
            // What the box holds is only what a box picks from here on,
            // not a plant clicked before.
            self.plants.picked.clear();
            self.plants.grass.clear();
            self.plants.pieces.clear();
        }
        let filter = &mut self.viewport.box_filter;
        for kind in crate::viewport::box_filter::BoxKind::ALL {
            filter.set(kind, kind == crate::viewport::box_filter::BoxKind::Plants);
        }
        self.viewport.box_grass = true;
    }

    /// What a Remove an area box took, by the kinds ticked under it: the
    /// plants it picked are narrowed to trees and bushes and to rocks as
    /// ticked, and the ground it reached on terrains that grow grass is
    /// kept for Delete to take the grass from, as the box's mode says.
    pub(super) fn remove_area_boxed(
        &mut self,
        grass: Vec<(InstanceId, Vec<u32>)>,
        mode: crate::viewport::BoxMode,
    ) {
        use crate::viewport::BoxMode;
        if self.terrain.plants_box.is_none() {
            return;
        }
        let kinds = self.terrain.remove;
        self.plants.picked.retain(|plant| {
            if crate::terrain_studio::is_rock(&plant.instance.source) {
                kinds.rocks
            } else {
                kinds.trees
            }
        });
        // Single trees of tree lines count as trees.
        if !kinds.trees {
            self.plants.pieces.clear();
        }
        if !kinds.grass {
            self.plants.grass.clear();
            return;
        }
        let world = &self.world;
        let grows = |terrain: InstanceId| {
            !world
                .all_below(terrain, |class| class == ClassName::GrassLayer)
                .is_empty()
        };
        let boxed: Vec<(InstanceId, Vec<u32>)> = grass
            .into_iter()
            .filter(|(terrain, _)| grows(*terrain))
            .collect();
        let have = &mut self.plants.grass;
        match mode {
            BoxMode::Replace => *have = boxed,
            BoxMode::Add => {
                for (terrain, samples) in boxed {
                    match have.iter_mut().find(|(known, _)| *known == terrain) {
                        Some((_, known)) => {
                            known.extend(samples);
                            known.sort_unstable();
                            known.dedup();
                        }
                        None => have.push((terrain, samples)),
                    }
                }
            }
            BoxMode::Remove => {
                for (terrain, samples) in boxed {
                    if let Some((_, known)) = have.iter_mut().find(|(known, _)| *known == terrain) {
                        let gone: std::collections::HashSet<u32> = samples.into_iter().collect();
                        known.retain(|at| !gone.contains(at));
                    }
                }
                have.retain(|(_, samples)| !samples.is_empty());
            }
        }
    }

    /// What Remove an area's box holds now, for its line under the
    /// buttons: "42 plants and the grass here", or `None` with nothing.
    pub(crate) fn remove_area_holds(&self) -> Option<String> {
        use axcenity_locale::{tr, tr_args};
        if self.terrain.plants_box.is_none() || !self.plants.any() {
            return None;
        }
        // Rocks are counted apart from the plants (2026-12-29 review).
        let rocks = self
            .plants
            .picked
            .iter()
            .filter(|plant| crate::terrain_studio::is_rock(&plant.instance.source))
            .count();
        // Tree lines' and scatters' single pieces are plants too.
        let plants = self.plants.picked.len() - rocks + self.plants.pieces.len();
        let mut parts: Vec<String> = Vec::new();
        match plants {
            0 => {}
            1 => parts.push(tr("1 plant").to_owned()),
            n => parts.push(tr_args("{count} plants", &[("count", &n)])),
        }
        match rocks {
            0 => {}
            1 => parts.push(tr("1 rock").to_owned()),
            n => parts.push(tr_args("{count} rocks", &[("count", &n)])),
        }
        if !self.plants.grass.is_empty() {
            parts.push(tr("the grass here").to_owned());
        }
        let mut said = parts.pop()?;
        if let Some(before) = parts.pop() {
            said = tr_args("{a} and {b}", &[("a", &before), ("b", &said)]);
        }
        while let Some(before) = parts.pop() {
            said = tr_args("{a}, {b}", &[("a", &before), ("b", &said)]);
        }
        // A capital to start, as a sentence.
        let mut letters = said.chars();
        let first = letters.next().map(|c| c.to_uppercase().collect::<String>());
        Some(format!(
            "{}{}.",
            first.unwrap_or_default(),
            letters.as_str()
        ))
    }

    /// Puts back the box filter Remove an area narrowed, if it did.
    fn put_back_box_filter(&mut self) {
        if let Some(filter) = self.terrain.plants_box.take() {
            self.viewport.box_filter = filter;
        }
        self.viewport.box_grass = false;
        self.plants.grass.clear();
    }

    /// Whether the Terrain Studio is in use: shown in Properties or on a
    /// tab of its own, in edit mode with a project open.
    pub(super) fn terrain_in_use(&self) -> bool {
        !self.playing()
            && self.project.is_some()
            && (self.terrain.shown || self.layout.is_open(Pane::Terrain))
    }

    /// Runs every frame, before the panels are drawn: finished jobs become
    /// previews, the viewport is told what to draw, and the studio's keys.
    pub(super) fn terrain_frame(&mut self, ctx: &egui::Context) {
        if self.playing() || self.project.is_none() {
            self.viewport.terrain.clear_overrides();
            return;
        }
        // A tool picked by its key shows the studio; closing its tab, where
        // someone docked one, puts the tool down.
        let tab = self.layout.is_open(Pane::Terrain);
        let tab_id = egui::Id::new("terrain tab was open");
        let tab_was = ctx.data(|d| d.get_temp::<bool>(tab_id)).unwrap_or(false);
        ctx.data_mut(|d| d.insert_temp(tab_id, tab));
        if tab_was && !tab {
            self.hide_terrain_studio();
        } else if self.terrain.tool.is_some() && !tab {
            self.terrain.shown = true;
        }
        // Remove an area is done once Box Select is off, a tool is picked
        // or the studio is put away: the box filter goes back.
        if self.terrain.plants_box.is_some()
            && (!self.viewport.box_mode || self.terrain.tool.is_some() || !self.terrain_in_use())
        {
            self.put_back_box_filter();
        }
        // In use without a tab, its rows go at the top of Properties
        // (`tool_panel.rs`); with Properties closed too, its tab opens.
        if self.terrain.shown && !tab {
            let pass = ctx.cumulative_pass_nr();
            self.tool_menus_wanted.insert(Pane::Terrain, pass);
            if pass > 5 && self.properties_drawn + 3 < pass {
                self.layout.open(Pane::Terrain);
                self.terrain.shown = false;
            }
        }
        self.terrain.resolve_target(&self.world, self.selected);
        // A preview or stroke for a terrain that's gone (deleted, or an insert undone).
        let alive = |id: InstanceId| crate::terrain_studio::terrains(&self.world).contains(&id);
        if self
            .terrain
            .preview
            .as_ref()
            .is_some_and(|p| !alive(p.terrain))
        {
            self.terrain.preview = None;
        }
        if self
            .terrain
            .stroke
            .as_ref()
            .is_some_and(|s| !alive(s.terrain))
        {
            self.terrain.stroke = None;
        }
        self.poll_terrain_job(ctx);

        // Generator settings changed: make a preview of them once they
        // settle, the first one too (before 2026-12-29 only a preview made
        // with the Preview button was remade, so a picked preset or a moved
        // slider seemed to do nothing). A tile being made or an erosion
        // preview isn't thrown away for it.
        if let Some(changed) = self.terrain.changed_at {
            let now = ctx.input(|input| input.time);
            let regenerating = self.terrain.tool == Some(TerrainTool::Generate)
                && self.terrain.live_preview
                && !self
                    .terrain
                    .job
                    .as_ref()
                    .is_some_and(|job| job.erosion || job.tile.is_some())
                && !self.terrain.preview.as_ref().is_some_and(|p| p.erosion);
            if !regenerating {
                self.terrain.changed_at = None;
            } else if now - changed >= LIVE_PREVIEW_DELAY {
                self.terrain.changed_at = None;
                self.start_generate();
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(
                    LIVE_PREVIEW_DELAY - (now - changed),
                ));
            }
        }

        let shown = self
            .terrain
            .preview
            .as_ref()
            .filter(|_| !self.terrain.comparing)
            .map(|p| (p.terrain, p.data.clone(), p.size));
        self.viewport.terrain.clear_overrides();
        if let Some((id, data, size)) = shown {
            let size = size.map(|s| Vec3::new(s.x, s.y, s.z));
            self.viewport.terrain.set_override(id, Some(data), size);
        }
        self.viewport.terrain.view = self.terrain.view;
        self.terrain_keys(ctx);
    }

    /// Carries out one of the panel's actions.
    pub(super) fn terrain_action(&mut self, action: TerrainAction) {
        if self.playing() {
            return;
        }
        let target = self.terrain.target;
        match action {
            TerrainAction::Create {
                width,
                length,
                height,
                samples,
            } => self.create_terrain(width, length, height, samples),
            TerrainAction::Target(id) => {
                self.terrain.target = Some(id);
                self.select_from_viewport(Some(id));
            }
            TerrainAction::AddLayer(preset) => {
                if let Some(terrain) = target {
                    self.add_terrain_layers(
                        terrain,
                        &[preset],
                        format!("Add {} Layer", preset.name),
                    );
                }
            }
            TerrainAction::AddLayerSet(preset) => {
                if let Some(terrain) = target {
                    let label = format!("Add {} Layers", preset.label());
                    self.add_terrain_layers(terrain, &layers_for(preset), label);
                }
            }
            TerrainAction::RemoveLayer(layer) => self.delete(layer),
            TerrainAction::MoveLayer(layer, up) => self.move_terrain_layer(layer, up),
            TerrainAction::SetLayer(layer, name, value)
            | TerrainAction::SetTerrain(layer, name, value) => {
                // A texture dropped on a map may be a global one.
                if let Value::String(path) = &value
                    && !self.use_global_asset(path)
                {
                    return;
                }
                let Some(instance) = self.world.get(layer) else {
                    return;
                };
                let label = format!("Change {name} of {}", instance.name());
                self.change(
                    layer,
                    Field::Property(name),
                    label,
                    vec![Edit::Property(name, value)],
                );
            }
            TerrainAction::PickLayerTexture(layer, name) => {
                self.apply(layer, Edit::PickTexture(name));
            }
            TerrainAction::FromToolbox(layer) => {
                self.open_toolbox(Some(crate::toolbox_panel::Target::TerrainLayer(layer)));
            }
            TerrainAction::UseTextureSet(layer, entry) => {
                if !self.use_global_asset(&entry.path) {
                    return;
                }
                self.apply_texture_set(&entry, Some(layer));
            }
            TerrainAction::AutoLayerSettings(layer) => self.auto_layer_settings(layer),
            TerrainAction::ImportTextureSet(layer) => self.import_texture_set(layer),
            TerrainAction::CopySurfaceAppearance(layer) => self.copy_surface_appearance(layer),
            TerrainAction::Select(id) => self.select_from_viewport(Some(id)),
            TerrainAction::SelectPlants => self.select_plants_mode(),
            TerrainAction::BoxPlants => self.box_plants_mode(),
            TerrainAction::DeletePlants => {
                self.delete_plants();
            }
            TerrainAction::PlantOne => {
                self.open_place(Some(super::place_browser::Shelf::Category(
                    super::place_browser::Category::Plants,
                )));
                // Room for a row or two of its tiles over the Terrain
                // Studio's.
                self.layout.give_height(Pane::Place, PLACE_ROOM);
            }
            TerrainAction::PaintPlants => self.open_scatter(),
            TerrainAction::FillLowGround(terrain) => self.fill_low_ground(terrain),
            TerrainAction::KeepFill => self.keep_fill(),
            TerrainAction::CancelFill => self.cancel_fill_preview(),
            TerrainAction::ClearPaintedWater(terrain) => self.clear_painted_water(terrain),
            TerrainAction::WaterLook(terrain, name) => self.water_look(terrain, name),
            TerrainAction::StartGenerate => self.start_generate(),
            TerrainAction::StartErode => self.start_erode(),
            TerrainAction::ApplyPreview => self.apply_preview(),
            TerrainAction::CancelPreview => {
                self.terrain.preview = None;
                self.terrain.pending_world = None;
            }
            TerrainAction::CancelJob => {
                if let Some(running) = &self.terrain.job {
                    running.job.cancel();
                }
                self.terrain.queued = None;
            }
            TerrainAction::ClearPaint => {
                let Some(terrain) = target else {
                    return;
                };
                let Some(data) = self.world.terrain(terrain) else {
                    return;
                };
                if data
                    .paint()
                    .iter()
                    .all(|weights| *weights == [0; MAX_TERRAIN_LAYERS])
                {
                    self.output
                        .info("The terrain has no painted materials to clear.");
                    return;
                }
                let mut cleared = (**data).clone();
                let all = cleared.bounds();
                cleared.paint_mut_in(all).fill([0; MAX_TERRAIN_LAYERS]);
                self.replace_terrain(
                    terrain,
                    "Clear Painted Materials".to_owned(),
                    &cleared,
                    None,
                );
            }
            TerrainAction::AddScatterRules(presets, grass, label) => {
                if let Some(terrain) = target {
                    self.add_scatter_rules(terrain, &presets, grass.as_ref(), label);
                }
            }
            TerrainAction::AddGrass(preset) => {
                if let Some(terrain) = target {
                    self.add_grass_layer(terrain, &preset);
                }
            }
            TerrainAction::PaintGrass(preset) => {
                if let Some(terrain) = target {
                    self.paint_grass_type(terrain, &preset);
                }
            }
            TerrainAction::Breeze => self.add_breeze(),
            TerrainAction::GenerateWorldPreset(index) => self.generate_world_preset(index),
            TerrainAction::ApplyWorldPreset(index) => {
                if let Some(terrain) = target {
                    self.apply_world_preset(terrain, index);
                }
            }
            TerrainAction::SaveWorldPreset(name) => {
                if let Some(terrain) = target {
                    self.save_world_preset(terrain, &name);
                }
            }
            TerrainAction::AddBiome(preset) => {
                if let Some(terrain) = target {
                    self.add_biome(terrain, &preset);
                }
            }
            TerrainAction::BakeScatter => {
                if let Some(terrain) = target {
                    self.bake_scatter(terrain);
                }
            }
            TerrainAction::Resample(samples) => self.resample_terrain(samples),
            TerrainAction::AddTile(side) => {
                if let Some(terrain) = target {
                    self.add_terrain_tile(terrain, side, self.terrain.tile_fill);
                }
            }
            TerrainAction::ImportHeightmap => self.import_heightmap(),
            TerrainAction::ExportHeightmap => self.export_heightmap(),
            TerrainAction::PickStampImage => self.pick_stamp_image(),
        }
    }

    /// A new flat terrain in the Workspace, with grass, dirt and rock
    /// layers, as one undo step. It's selected and ready to sculpt.
    fn create_terrain(&mut self, width: f32, length: f32, height: f32, samples: usize) {
        let samples_z = samples_along(samples, width, length);
        let data =
            match TerrainData::flat(samples, samples_z, axcenity_core::DEFAULT_TERRAIN_HEIGHT) {
                Ok(data) => data,
                Err(err) => {
                    self.output
                        .error(format!("Could not make the terrain: {err}"));
                    return;
                }
            };
        let size = Vector3::new(width, height, length);
        if let Some(id) = self.insert_terrain(size, data, Preset::RollingHills, None) {
            self.select_from_viewport(Some(id));
            self.terrain.target = Some(id);
            if self.terrain.tool.is_none() {
                self.terrain.pick(Some(TerrainTool::Raise));
            }
            self.show_terrain_studio();
        }
    }

    /// Puts a new Terrain of `size` units with landscape `data` at the end
    /// of the Workspace, with `preset`'s layers inside, as one undo step
    /// (`label`, or `Insert <name>`). Its flat ground (a quarter of the way
    /// up) sits at Y = 0.
    pub(in crate::app) fn insert_terrain(
        &mut self,
        size: Vector3,
        data: TerrainData,
        preset: Preset,
        label: Option<String>,
    ) -> Option<InstanceId> {
        let folder = self.project.as_ref()?.folder.clone();
        let id = self.world.create(ClassName::Terrain).ok()?;
        let workspace = self.world.workspace();
        let name = tree::unique_name(&self.world, workspace, "Terrain");
        let taken = terrain_folders(&self.world);
        let data_folder = axcenity_project::new_terrain_folder(&folder, &name, &taken);
        let properties = [
            ("Size", Value::Vector3(size)),
            (
                "Position",
                Value::Vector3(Vector3::new(0.0, -0.25 * size.y, 0.0)),
            ),
            ("DataFolder", Value::String(data_folder)),
        ];
        for (property, value) in properties {
            self.world
                .set_property(id, property, value)
                .expect("a Terrain has these properties");
        }
        self.world.set_name(id, &name).expect("just made");
        self.world.set_terrain(id, Arc::new(data));
        // Its layers go inside it before it's placed, so one step adds all.
        for preset in layers_for(preset) {
            if let Some(layer) = new_layer(&mut self.world, Some(&folder), id, &preset, size.y) {
                let _ = self.world.set_parent(layer, Some(id));
            }
        }
        // A ground plate whose top is the terrain's flat ground would
        // flicker through it: the terrain takes its place, in the same step.
        let mut moves = Vec::new();
        for plate in ground_plates_under(&self.world, size) {
            let before = history::place_of(&self.world, plate);
            if history::put(&mut self.world, plate, None).is_ok() {
                let plate_name = self.world.get(plate).map_or("", |p| p.name()).to_owned();
                self.output.info(format!(
                    "{name} takes the place of the {plate_name} plate, whose top was its flat \
                     ground and would flicker through it. Undo puts the plate back."
                ));
                moves.push(history::Move {
                    id: plate,
                    before,
                    after: None,
                });
            }
        }
        // A spawn pad standing on that ground (the template's) is hidden in
        // it: still where players spawn, on the terrain over it, but not a
        // grey slab poking through the grass.
        let mut properties = Vec::new();
        for pad in spawn_pads_on(&self.world, size) {
            let Some(position) = self
                .world
                .get(pad)
                .and_then(|p| p.property("Position"))
                .and_then(Value::as_vector3)
            else {
                continue;
            };
            let height = self
                .world
                .get(pad)
                .and_then(|p| p.property("Size"))
                .and_then(Value::as_vector3)
                .map_or(1.0, |size| size.y);
            let sunk = Vector3::new(position.x, -0.5 * height, position.z);
            for (field, after) in [
                ("Transparency", Value::Number(1.0)),
                ("CanCollide", Value::Bool(false)),
                ("CastShadow", Value::Bool(false)),
                ("Position", Value::Vector3(sunk)),
            ] {
                let Some(before) = self.world.get(pad).and_then(|p| p.property(field).cloned())
                else {
                    continue;
                };
                if self.world.set_property(pad, field, after.clone()).is_ok() {
                    properties.push(history::PropertyEdit {
                        id: pad,
                        field: history::Field::Property(field),
                        before,
                        after,
                    });
                }
            }
            let pad_name = self.world.get(pad).map_or("", |p| p.name()).to_owned();
            self.output.info(format!(
                "{pad_name} is hidden in {name}'s ground: players still spawn there, on the \
                 terrain over it. Undo shows it again."
            ));
        }
        let end = self.world.get(workspace).map_or(0, |w| w.children().len());
        let place = Place {
            parent: workspace,
            index: end,
        };
        if let Err(err) = history::put(&mut self.world, id, Some(place)) {
            self.output.error(format!("Could not do that: {err}"));
            return None;
        }
        moves.push(history::Move {
            id,
            before: None,
            after: Some(place),
        });
        let label = label.unwrap_or_else(|| format!("Insert {name}"));
        self.history
            .record_tree_and_properties(&mut self.world, label, moves, properties);
        Some(id)
    }

    /// Play starts: strokes, previews and jobs belong to editing.
    pub(super) fn put_terrain_tools_down(&mut self) {
        self.finish_stroke();
        self.terrain.preview = None;
        if let Some(running) = self.terrain.job.take() {
            running.job.cancel();
        }
        self.terrain.queued = None;
        self.terrain.changed_at = None;
        self.viewport.terrain.clear_overrides();
    }

    /// Another world was loaded: nothing under way belongs to it.
    pub(super) fn forget_terrain_work(&mut self) {
        self.terrain.stroke = None;
        self.put_terrain_tools_down();
        self.terrain.target = None;
        self.terrain.open_layer = None;
        self.viewport.terrain.clear();
    }
}

/// The Workspace's ground plates that a new terrain of `size`, its flat
/// ground at Y = 0 and centred on the origin ([`EditorApp::insert_terrain`]),
/// would cover: anchored, thin Parts straight in the Workspace whose top is
/// at Y = 0 and which lie inside its edges, such as the Ground template's.
fn ground_plates_under(world: &World, size: Vector3) -> Vec<InstanceId> {
    let workspace = world.workspace();
    let Some(children) = world.get(workspace).map(|w| w.children().to_vec()) else {
        return Vec::new();
    };
    children
        .into_iter()
        .filter(|&child| {
            let Some(part) = world.get(child) else {
                return false;
            };
            let vector = |name| part.property(name).and_then(Value::as_vector3);
            let (Some(position), Some(extent)) = (vector("Position"), vector("Size")) else {
                return false;
            };
            let level = part.property("Orientation").and_then(Value::as_vector3);
            part.class() == ClassName::Part
                && part.property("Anchored") == Some(&Value::Bool(true))
                && level.is_none_or(|turn| turn.x.abs() < 0.01 && turn.z.abs() < 0.01)
                && extent.y <= 2.0
                && (position.y + extent.y * 0.5).abs() < 0.01
                && position.x.abs() + extent.x * 0.5 <= size.x * 0.5 + 0.01
                && position.z.abs() + extent.z * 0.5 <= size.z * 0.5 + 0.01
        })
        .collect()
}

/// The Workspace's visible SpawnPoints standing on a new terrain's flat
/// ground (their bottom at Y = 0, inside its edges), such as the Ground
/// template's pad.
fn spawn_pads_on(world: &World, size: Vector3) -> Vec<InstanceId> {
    let Some(children) = world.get(world.workspace()).map(|w| w.children().to_vec()) else {
        return Vec::new();
    };
    children
        .into_iter()
        .filter(|&child| {
            let Some(pad) = world.get(child) else {
                return false;
            };
            let vector = |name| pad.property(name).and_then(Value::as_vector3);
            let (Some(position), Some(extent)) = (vector("Position"), vector("Size")) else {
                return false;
            };
            let shown = pad
                .property("Transparency")
                .and_then(Value::as_number)
                .is_none_or(|t| t < 1.0);
            pad.class() == ClassName::SpawnLocation
                && shown
                && (position.y - extent.y * 0.5).abs() < 0.01
                && position.x.abs() <= size.x * 0.5
                && position.z.abs() <= size.z * 0.5
        })
        .collect()
}

#[cfg(test)]
mod biome_tests;
#[cfg(test)]
mod generate_tests;
#[cfg(test)]
mod grass_tests;
#[cfg(test)]
mod scatter_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tile_tests;
#[cfg(test)]
mod world_preset_tests;
