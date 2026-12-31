//! The Terrain Studio: a dockable panel for shaping and painting Terrains.
//!
//! At the top, the terrain being edited (or a way to make one). Then three
//! tabs (`tabs.rs`), each with its row of tools: Sculpt (Raise / Lower,
//! Smooth, Flatten, Sculpt, Stamp, Noise, Holes), Materials (Paint, Auto
//! Materials, then the terrain's layers, biomes and scatter rules) and
//! Terrain (Generate, Erosion, Masks, then its tiles, water and data). Painting
//! plants and props by hand is the Scatter pane (`scatter_pane.rs`).
//! Under the tools, only the settings of the tool picked, with the rarely
//! needed ones folded away; at the bottom, how the viewport shows the
//! terrain, on every tab.
//!
//! With a brush picked, the viewport's left button sculpts or paints (see
//! `viewport.rs`), Shift does the opposite (lowers, erases), and Alt+click
//! samples (Flatten's height, Paint's layer). `[` and `]` change the size.
//! Escape puts the brush down.
//!
//! The panel doesn't change the world. [`TerrainStudio::show`] returns
//! [`TerrainAction`]s, and the app (`app/terrain.rs`) carries them out, as
//! undo steps. Generating and eroding run on another thread; their result
//! is previewed in the viewport (without touching the world) until Apply.

mod coast;
mod grade;
mod land_pictures;
mod mouth;
mod presets;
mod river;
mod tabs;

pub(crate) mod biomes;
pub(crate) mod grass;
mod layers;
pub(crate) mod scatter;
mod tiles;
mod tool_settings;
mod water;
#[cfg(test)]
pub(crate) use water::water_cover;
pub(crate) mod world_presets;

use axcenity_editor_kit::numeric;
use axcenity_locale::{tr, tr_args, tr_key};
use layers::*;

use std::collections::HashMap;
use std::sync::Arc;

use axcenity_core::{ClassName, Color3, InstanceId, MAX_TERRAIN_LAYERS, TerrainData, Value, World};
use axcenity_render::TerrainView;
use axcenity_terrain::brush::{
    Brush, Curve, FlattenMode, PaintMode, SculptMode, Shape, Stamp, StampMode, StampShape, Symmetry,
};
use axcenity_terrain::erosion::{HydraulicSettings, ThermalSettings};
use axcenity_terrain::generate::{GeneratorSettings, Preset};
use axcenity_terrain::job::Job;
use eframe::egui;

use crate::asset_browser::{AssetEntry, AssetKind, AssetPayload, TexturePick};
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets::{self, Role};

pub use axcenity_editor_tools::terrain_tool::TerrainTool;
pub use biomes::{BiomePreset, biome_of, biomes};
#[cfg(test)]
pub use coast::BeachGround;
pub use coast::{CoastTool, no_sea, shore_label};
pub use grade::{GradeShape, GradeTool, side_text};
pub use grass::GrassPreset;
pub use mouth::MouthTool;
#[cfg(test)]
pub use presets::DUNE_WIND;
pub use presets::Rule as LayerRule;
pub use presets::{
    BARK_MULCH, DIRT, GRAVEL, LayerPreset, PACKED_EARTH, PATH_GRAVEL, ground_texture_files,
    layers_for, path_layer,
};
pub use river::RiverTool;
pub use scatter::{RulePreset, scatter_rules};

pub use tabs::{LAND_IN_BAR, StudioTab};
pub use water::{BankPlanting, bank_planting};
pub use world_presets::built_in_world_presets;

/// A TerrainLayer's map properties, with what the studio calls them.
pub const LAYER_MAPS: [(&str, &str); 6] = [
    ("ColorMap", tr_key("Color")),
    ("NormalMap", tr_key("Normal")),
    ("RoughnessMap", tr_key("Roughness")),
    ("MetalnessMap", tr_key("Metalness")),
    ("AmbientOcclusionMap", tr_key("Occlusion")),
    ("HeightMap", tr_key("Height")),
];

/// The resolutions offered for a terrain, in samples along a side.
pub const RESOLUTIONS: [usize; 5] = [129, 257, 513, 1025, 2049];

/// How a generated landscape joins the terrain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Combine {
    /// It becomes the terrain.
    #[default]
    Replace,
    /// Its hills and dips are added to the ground already there.
    Add,
}

/// How a new tile's ground is made (the Tiles section).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileFill {
    /// The landscape goes on: the tile's generator settings moved one tile
    /// along, eased into the edge it joins.
    #[default]
    Continue,
    /// Flat ground at the edge's height, eased into the edge.
    Flat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ErosionKind {
    #[default]
    Hydraulic,
    Thermal,
}

/// How many raindrops hydraulic erosion runs, per sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    Draft,
    #[default]
    Normal,
    High,
}

impl Quality {
    pub fn droplets_per_sample(self) -> f32 {
        match self {
            Quality::Draft => 0.25,
            Quality::Normal => 0.8,
            Quality::High => 2.0,
        }
    }
}

/// The flood Fill the low ground shows before it's kept: the terrain's
/// Water and WaterLevel are set to it in the world (not as an undo step),
/// so the Scene View shows it, and put back on Cancel or when the Water
/// step is left (coordinator 2026-12-29: one click flooding a whole flat
/// map would be a shock).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FillPreview {
    pub terrain: InstanceId,
    /// The previewed level, world Y, and the share of the ground under it.
    pub level: f32,
    pub share: f32,
    /// The terrain's Water and WaterLevel before.
    pub before: (bool, f64),
    /// What's already made that it would put under water.
    pub drowns: Drowned,
}

/// What a flood would put under water that someone made: painted ponds
/// and rivers, and pieces standing on the ground (trees, rocks, parts).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Drowned {
    /// Samples of painted water under the flood.
    pub water: usize,
    /// Pieces whose ground is under it.
    pub pieces: usize,
}

/// What the app should do, from the panel.
#[derive(Clone, Debug, PartialEq)]
pub enum TerrainAction {
    /// Put the terrain tool down so a click in the Scene View selects a
    /// plant (to move, change or delete it: `app/plant_selection.rs`).
    SelectPlants,
    /// Box Select picking up only plants, to take away those in an area:
    /// drag a box, then Delete.
    BoxPlants,
    /// Delete what Remove an area's box holds.
    DeletePlants,
    /// The Place panel at its Plants, to stand one tree or bush.
    PlantOne,
    /// The Scatter pane, to paint many plants at once.
    PaintPlants,
    /// Show the terrain's flood at a level that puts some of its ground
    /// under water (if the one it has would cover none or most), as a
    /// preview: Fill it keeps it, Cancel puts it back.
    FillLowGround(InstanceId),
    /// Keep the previewed flood, as one undo step.
    KeepFill,
    /// Put the flood back as it was before the preview.
    CancelFill,
    /// Take away all the terrain's painted water, as one undo step.
    ClearPaintedWater(InstanceId),
    /// Give the terrain's water (its flood, lakes and rivers share it) the
    /// look of the water preset named, as one undo step.
    WaterLook(InstanceId, &'static str),
    /// A new flat terrain this many units across, tall and long, with
    /// `samples` samples along X.
    Create {
        width: f32,
        length: f32,
        height: f32,
        samples: usize,
    },
    /// Edit this terrain (and select it).
    Target(InstanceId),
    AddLayer(LayerPreset),
    /// Add the layers that suit a landscape preset.
    AddLayerSet(Preset),
    RemoveLayer(InstanceId),
    /// Move a layer up (true) or down the list.
    MoveLayer(InstanceId, bool),
    /// Change a layer's property, as an undo step.
    SetLayer(InstanceId, &'static str, Value),
    /// Change the terrain's own property (its water), as an undo step.
    SetTerrain(InstanceId, &'static str, Value),
    /// Pick a texture file for a layer's map.
    PickLayerTexture(InstanceId, &'static str),
    /// Fill every map of a layer from a texture set in the project.
    UseTextureSet(InstanceId, AssetEntry),
    /// Opens the Toolbox on Textures; the next texture got fills the layer.
    FromToolbox(InstanceId),
    /// Set a layer's roughness, metalness and normal strength to suit its maps.
    AutoLayerSettings(InstanceId),
    /// Pick several texture files, sorted into the layer's maps by name.
    ImportTextureSet(InstanceId),
    /// Copy the selected SurfaceAppearance's maps into the layer.
    CopySurfaceAppearance(InstanceId),
    Select(InstanceId),
    /// Start making a preview (generated or eroded).
    StartGenerate,
    StartErode,
    ApplyPreview,
    CancelPreview,
    CancelJob,
    /// Take away all hand-painted materials.
    ClearPaint,
    /// Add ScatterRules from these presets to the end, with a GrassLayer
    /// from this preset if there's one, as one undo step with this label.
    AddScatterRules(Vec<RulePreset>, Option<GrassPreset>, String),
    /// Add a GrassLayer from this preset to the end, as an undo step.
    AddGrass(GrassPreset),
    /// Paint with this preset's grass type: the terrain's painted layer of
    /// its name, or a new one (an undo step).
    PaintGrass(GrassPreset),
    /// Set a light breeze blowing (the Workspace's GlobalWind), so grass
    /// sways, as an undo step.
    Breeze,
    /// Generate the landscape of world preset N (of the context's list);
    /// applying the preview also sets up its objects and water.
    GenerateWorldPreset(usize),
    /// Replace the terrain's layers, biomes, rules and water with world
    /// preset N's, keeping its shape, as one undo step.
    ApplyWorldPreset(usize),
    /// Save the terrain's setup as a world preset with this name in the
    /// project's presets folder.
    SaveWorldPreset(String),
    /// Add a Biome from this preset (with its ground layer and rules), as
    /// one undo step.
    AddBiome(BiomePreset),
    /// Turn what the scatter rules placed into painted foliage and switch
    /// the rules off, as one undo step.
    BakeScatter,
    /// Change the terrain's resolution (samples along X).
    Resample(usize),
    /// Add a tile beside the terrain on this side, made the studio's
    /// `tile_fill` way, as one undo step.
    AddTile(axcenity_terrain::tiles::Side),
    ImportHeightmap,
    ExportHeightmap,
    PickStampImage,
}

/// Work running for the studio.
pub struct RunningJob {
    pub terrain: InstanceId,
    /// What it's doing, such as "Generating".
    pub label: &'static str,
    /// The undo step its result makes when applied, such as "Generate Island".
    pub title: String,
    pub job: Job<JobResult>,
    /// True for erosion alone (not on top of a generated preview).
    pub erosion: bool,
    /// Making a new tile beside `terrain` on this side: the result goes
    /// into the world as that tile, not into a preview.
    pub tile: Option<axcenity_terrain::tiles::Side>,
}

/// What a job made.
pub struct JobResult {
    pub data: TerrainData,
    /// A new Size for the terrain, if generating changed it.
    pub size: Option<axcenity_core::Vector3>,
}

/// A landscape shown in the viewport but not yet in the world.
pub struct Preview {
    pub terrain: InstanceId,
    pub data: Arc<TerrainData>,
    pub size: Option<axcenity_core::Vector3>,
    /// The undo step's name, such as "Generate Mountain Range".
    pub label: String,
    pub erosion: bool,
}

/// A stroke under way.
pub struct ActiveStroke {
    pub terrain: InstanceId,
    pub operation: axcenity_terrain::brush::Operation,
    pub stroke: axcenity_terrain::brush::Stroke,
    pub recorder: axcenity_terrain::brush::EditRecorder,
    pub label: String,
    /// Stamps happen once per click.
    pub once: bool,
    /// What else each stamp does, under the same brush: a Paint stroke of
    /// a grass layer also paints grass blades (`app/terrain/grass_blades.rs`).
    pub also: Vec<axcenity_terrain::brush::Operation>,
    /// The GrassLayer the stroke added for `also`, put into the tree as
    /// part of the stroke's undo step.
    pub added: Option<InstanceId>,
}

/// The size of a new terrain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NewTerrain {
    pub width: f32,
    pub length: f32,
    pub height: f32,
    pub samples: usize,
}

impl Default for NewTerrain {
    fn default() -> Self {
        Self {
            width: 512.0,
            length: 512.0,
            height: 128.0,
            samples: 257,
        }
    }
}

/// What Remove an area's box takes away (all on to start).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemoveKinds {
    pub trees: bool,
    pub rocks: bool,
    pub grass: bool,
}

impl Default for RemoveKinds {
    fn default() -> Self {
        RemoveKinds {
            trees: true,
            rocks: true,
            grass: true,
        }
    }
}

/// Whether a plant counts as a rock for Remove an area: the built-in
/// boulders and rock faces, and models named for rocks or stones.
pub fn is_rock(source: &axcenity_core::FoliageSource) -> bool {
    use axcenity_core::{FoliageProp, FoliageSource};
    match source {
        FoliageSource::Prop(FoliageProp::Rock | FoliageProp::Cliff) => true,
        FoliageSource::Model(path) => {
            let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_lowercase();
            ["rock", "boulder", "stone", "pebble", "cliff", "scree"]
                .iter()
                .any(|word| name.contains(word))
        }
        _ => false,
    }
}

/// The Terrain Studio's settings and what's under way. The settings are
/// preferences: they stay when another project is opened.
pub struct TerrainStudio {
    /// The tool picked, or `None` when the terrain isn't being edited.
    /// Pick one with [`TerrainStudio::pick`], so its tab remembers it.
    pub tool: Option<TerrainTool>,
    /// The tab shown while no tool is held (see [`TerrainStudio::tab`]).
    tab: StudioTab,
    /// True once the tab shown last run has been read from egui's memory.
    tab_restored: bool,
    /// The selection the panel last saw, to notice a new one.
    last_selected: Option<InstanceId>,
    /// The terrain being edited.
    pub target: Option<InstanceId>,
    pub brush: Brush,
    /// Each step's brush size while another step's brush is held, by
    /// [`StudioTab::ALL`]'s order (`tabs.rs` `swap_brush_size`).
    brush_sizes: [Option<f32>; 4],
    /// The step whose size `brush` has: the last brush held's, Land's
    /// before any.
    last_brush_step: StudioTab,
    pub sculpt: SculptMode,
    pub terrace_step: f32,
    pub flatten_mode: FlattenMode,
    /// Flatten's height (world Y), used when not taken from the stroke.
    pub flatten_height: f32,
    pub flatten_from_stroke: bool,
    /// The Grade tool's settings and its first click.
    pub grade: GradeTool,
    /// The River tool's settings and the points clicked so far.
    pub river: RiverTool,
    /// The Tunnel Mouth tool's settings.
    pub mouth: MouthTool,
    /// The Coast tool's settings and points.
    pub coast: CoastTool,
    pub noise_amplitude: f32,
    pub noise_scale: f32,
    pub noise_seed: u64,
    pub stamp: Stamp,
    /// The custom stamp's image in the project, if one was picked.
    pub stamp_image: Option<String>,
    /// The layer Paint paints (an index into the terrain's layers).
    pub paint_layer: usize,
    pub paint_mode: PaintMode,
    /// Where the Water brush's surface rests: `water_depth` units above
    /// where the stroke starts, or at `water_level` (world Y).
    pub water_from_stroke: bool,
    pub water_depth: f32,
    pub water_level: f32,
    /// Whether the Lake brush digs its pond (`pond_depth` deep, its water
    /// `brush::pond_below` under where the stroke starts) rather than pouring
    /// water at a set height into a hollow (`brush::dig_pond`).
    pub water_dig: bool,
    pub pond_depth: f32,
    /// Whether water painted or a river dug on a terrain not yet planted
    /// by the water plants its banks: reeds, sedge tufts and stones along
    /// every water's edge (`BANK_SET`, added as scatter rules once,
    /// `app/terrain/water_edge.rs`).
    pub plant_banks: bool,
    /// The grass blades painting a grass layer grows where it's painted
    /// (`app/terrain/grass_blades.rs`), the kind last used.
    pub blades: grass::PaintedBlades,
    /// Whether `blades` was read back from egui's memory yet.
    pub blades_restored: bool,
    /// Layers painting doesn't take from.
    pub locked: [bool; MAX_TERRAIN_LAYERS],
    /// The painted GrassLayer the Grass brush paints (the terrain's first
    /// when this isn't one of them).
    pub grass_type: Option<InstanceId>,
    /// Whether Shift with the Grass brush erases every type, or only
    /// `grass_type`.
    pub grass_erase_all: bool,
    /// Whether the Grass brush paints a type or thins whatever grass grows.
    pub grass_mode: GrassMode,
    /// What share of the grass a Thin stroke leaves, in percent: 0 takes
    /// it all away (Remove grass).
    pub grass_leave: f32,
    /// The layer whose material is shown for editing.
    pub open_layer: Option<InstanceId>,
    /// What the open layer's texture pickers are searching for.
    texture_search: String,
    pub view: TerrainView,
    pub generator: GeneratorSettings,
    /// The preset the generator's settings came from, kept while they say
    /// Custom: what each setting's ↺ and Reset go back to.
    pub generator_base: Preset,
    pub new_terrain: NewTerrain,
    /// The terrain `new_terrain` was last set from: generating over a
    /// terrain starts at its own size, so it isn't resized by surprise.
    pub size_of: Option<InstanceId>,
    pub combine: Combine,
    /// Whether a new landscape keeps what's on the old ground (its roads
    /// laid again, its paint, holes and painted plants) or starts bare.
    pub keep_on_ground: bool,
    pub setup_materials: bool,
    /// Make a new preview by itself when a setting changes.
    pub live_preview: bool,
    pub erosion: ErosionKind,
    pub hydraulic: HydraulicSettings,
    pub thermal: ThermalSettings,
    pub quality: Quality,
    pub job: Option<RunningJob>,
    /// A job asked for while another was still stopping.
    pub queued: Option<bool>,
    pub preview: Option<Preview>,
    /// True while "Compare" is held: the terrain is shown as it is.
    pub comparing: bool,
    /// The studio is in use without a tab of its own: its rows are at the
    /// top of Properties and its bar is over the Scene View (2026-12-29:
    /// a tool's options in Properties, `app/tool_panel.rs`). The ribbon's
    /// Terrain button, picking a tool and making a terrain turn it on; the
    /// button again, or × with no tool held, turns it off.
    pub shown: bool,
    /// The Scene View's box filter as it was before Remove an area made it
    /// pick up only plants, put back when that's done.
    pub plants_box: Option<crate::viewport::box_filter::BoxFilter>,
    /// Whether the terrain the panel showed last was flat (no shape yet),
    /// for the Land step's Generate button: (terrain, when looked at in
    /// egui seconds, flat). Looked at again every half second.
    flat: Option<(InstanceId, f64, bool)>,
    /// What the terrain the Water step showed last holds: (terrain, when
    /// looked at, the flood's level then, what it covers). Looked at again
    /// every half second, or when the level moves.
    water_cover: Option<(InstanceId, f64, Option<f32>, water::WaterCover)>,
    /// Fill the low ground's preview, while it waits for Fill it or Cancel.
    pub(crate) fill_preview: Option<FillPreview>,
    /// What Remove an area's box held when the panel was last drawn, to
    /// scroll to its line when a new box is drawn.
    held_box: Option<String>,
    /// What Remove an area's box takes: trees and bushes, rocks, grass.
    pub remove: RemoveKinds,
    /// When a generator setting last changed (egui seconds), to make a
    /// new preview once they stop changing.
    pub changed_at: Option<f64>,
    pub stroke: Option<ActiveStroke>,
    /// The world preset picked in the Generate tool (of the context's list).
    pub world_preset: usize,
    /// The world preset whose objects and water the preview's Apply puts
    /// in, if the preview was made from one.
    pub pending_world: Option<axcenity_project::WorldPreset>,
    /// The name Save as preset uses.
    pub preset_name: String,
    /// How the Tiles section's Add tile makes the new tile's ground.
    pub tile_fill: TileFill,
    /// The Land step's pictures of each landscape, once made.
    land_pictures: land_pictures::LandPictures,
}

/// What the Grass brush does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrassMode {
    /// Paints the picked grass type (Shift erases).
    Paint,
    /// Thins whatever grass grows there, of every type, until
    /// `grass_leave` percent of it is left (Shift brings it back). This
    /// reaches the grass a layer grows over its whole ground too.
    Thin,
}

/// The share of the grass Thin leaves at first, in percent.
pub const GRASS_THIN_LEAVE: f32 = 50.0;

impl Default for TerrainStudio {
    fn default() -> Self {
        Self {
            tool: None,
            tab: StudioTab::Land,
            tab_restored: false,
            last_selected: None,
            target: None,
            brush: Brush::default(),
            brush_sizes: [None; 4],
            last_brush_step: StudioTab::Land,
            sculpt: SculptMode::Hill,
            terrace_step: 4.0,
            flatten_mode: FlattenMode::Both,
            flatten_height: 0.0,
            flatten_from_stroke: true,
            grade: GradeTool::default(),
            river: RiverTool::default(),
            mouth: MouthTool::default(),
            coast: CoastTool::default(),
            noise_amplitude: 4.0,
            noise_scale: 12.0,
            noise_seed: 1,
            stamp: Stamp::default(),
            stamp_image: None,
            paint_layer: 0,
            paint_mode: PaintMode::Blend,
            water_from_stroke: true,
            water_depth: 3.0,
            water_dig: true,
            pond_depth: 1.5,
            water_level: 0.0,
            plant_banks: true,
            blades: grass::PaintedBlades::default(),
            blades_restored: false,
            locked: [false; MAX_TERRAIN_LAYERS],
            grass_type: None,
            grass_erase_all: true,
            grass_mode: GrassMode::Paint,
            grass_leave: GRASS_THIN_LEAVE,
            open_layer: None,
            texture_search: String::new(),
            view: TerrainView::Shaded,
            generator: Preset::RollingHills.settings(),
            generator_base: Preset::RollingHills,
            new_terrain: NewTerrain::default(),
            size_of: None,
            combine: Combine::Replace,
            keep_on_ground: true,
            setup_materials: true,
            live_preview: true,
            erosion: ErosionKind::Hydraulic,
            hydraulic: HydraulicSettings::default(),
            thermal: ThermalSettings::default(),
            quality: Quality::Normal,
            job: None,
            queued: None,
            preview: None,
            comparing: false,
            shown: false,
            plants_box: None,
            flat: None,
            water_cover: None,
            fill_preview: None,
            held_box: None,
            remove: RemoveKinds::default(),
            changed_at: None,
            stroke: None,
            world_preset: 0,
            pending_world: None,
            preset_name: String::new(),
            tile_fill: TileFill::Continue,
            land_pictures: Default::default(),
        }
    }
}

/// What the panel needs to know about the editor.
pub struct StudioContext<'a> {
    pub world: &'a World,
    pub selected: Option<InstanceId>,
    /// False during Play, or with no project open: nothing can be changed.
    pub editing: bool,
    /// The time (egui seconds), for previews that wait for settings to settle.
    pub time: f64,
    /// The project's texture sets and textures, for an open layer's
    /// pickers. Empty while no layer is open.
    pub textures: &'a [TexturePick],
    /// Thumbnails of the layers' maps by path, once read: every layer's
    /// color map, and all the open layer's maps.
    pub pictures: &'a HashMap<String, egui::TextureHandle>,
    /// The world presets the Generate tool offers: the built-in ones, then
    /// the project's own.
    pub world_presets: &'a [axcenity_project::WorldPreset],
    /// What Remove an area's box holds, for the line over its Delete
    /// ("42 plants and the grass here."), or `None` with nothing boxed.
    pub area_holds: Option<String>,
}

/// Every Terrain in the Workspace, in tree order.
pub fn terrains(world: &World) -> Vec<InstanceId> {
    world
        .descendants(world.workspace())
        .into_iter()
        .filter(|&id| world.get(id).map(|i| i.class()) == Some(ClassName::Terrain))
        .collect()
}

/// The Terrain `id` is, or is inside (a selected TerrainLayer's terrain).
pub fn terrain_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    let instance = world.get(id)?;
    match instance.class() {
        ClassName::Terrain => Some(id),
        ClassName::TerrainLayer
        | ClassName::ScatterRule
        | ClassName::Biome
        | ClassName::GrassLayer => {
            let parent = instance.parent()?;
            match world.get(parent)?.class() {
                ClassName::Terrain => Some(parent),
                // A rule inside a Biome.
                ClassName::Biome if instance.class() == ClassName::ScatterRule => {
                    terrain_of(world, parent)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

impl TerrainStudio {
    /// The terrain to edit: the one picked, if it's still in the world, or
    /// the selected one, or the first.
    pub fn resolve_target(
        &mut self,
        world: &World,
        selected: Option<InstanceId>,
    ) -> Option<InstanceId> {
        let all = terrains(world);
        if let Some(from_selection) = selected.and_then(|id| terrain_of(world, id))
            && all.contains(&from_selection)
        {
            self.target = Some(from_selection);
        }
        if self.target.is_none_or(|target| !all.contains(&target)) {
            self.target = all.first().copied();
        }
        self.target
    }

    /// True while a brush is in the viewport's hands.
    pub fn brushing(&self) -> bool {
        self.tool.is_some_and(TerrainTool::is_brush)
            && self.target.is_some()
            && self.preview.is_none()
    }

    /// The brush's color in the viewport: the accent for sculpting, the
    /// layer's own color for painting.
    pub fn brush_color(&self, world: &World, accent: egui::Color32) -> egui::Color32 {
        if self.tool == Some(TerrainTool::Water) {
            return egui::Color32::from_rgb(70, 160, 230);
        }
        if self.tool == Some(TerrainTool::Grass) {
            let painted = self
                .target
                .map(|terrain| grass::painted_grass(world, terrain))
                .unwrap_or_default();
            let layer = self
                .grass_type
                .filter(|id| painted.iter().any(|(p, _)| p == id))
                .or(painted.first().map(|&(id, _)| id));
            return layer.map_or(egui::Color32::from_rgb(110, 170, 70), |layer| {
                grass::swatch(world, layer)
            });
        }
        if self.tool != Some(TerrainTool::Paint) {
            return accent;
        }
        let layer = self.target.and_then(|terrain| {
            axcenity_terrain::materials::layers(world, terrain)
                .get(self.paint_layer)
                .copied()
        });
        layer
            .and_then(|layer| world.get(layer)?.property("Color")?.as_color3())
            .map_or(accent, |c| {
                egui::Color32::from_rgb(
                    (c.r * 255.0) as u8,
                    (c.g * 255.0) as u8,
                    (c.b * 255.0) as u8,
                )
            })
    }

    /// Draws the panel and returns what was asked for.
    pub fn show(&mut self, ui: &mut egui::Ui, cx: &StudioContext) -> Vec<TerrainAction> {
        let mut actions = Vec::new();
        let target = self.resolve_target(cx.world, cx.selected);
        self.settle_tab(ui.ctx(), cx);
        // A new landscape's Use this landscape and Cancel stay below the
        // scrolling part, so they show however short the panel is.
        if self.tool == Some(TerrainTool::Generate)
            && let Some(terrain) = target
        {
            let margin = if roomy(ui) { 6 } else { 2 };
            egui::Panel::bottom("terrain land footer")
                .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, margin)))
                .show_separator_line(false)
                .resizable(false)
                .show(ui, |ui| {
                    ui.add_enabled_ui(cx.editing, |ui| {
                        self.generate_footer(ui, cx, terrain, &mut actions);
                    });
                });
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.add_enabled_ui(cx.editing, |ui| {
                    self.header(ui, cx, target, &mut actions);
                    let Some(terrain) = target else {
                        self.empty_state(ui, &mut actions);
                        return;
                    };
                    if roomy(ui) {
                        ui.add_space(6.0);
                    }
                    let tab = self.tab();
                    // The steps and tools are in the Scene View's bar
                    // (`app/terrain_pill.rs`), not here as well: the panel
                    // is the held tool's options.
                    self.heading(ui, tab);
                    self.status(ui, &mut actions);
                    let flat = self.tool.is_none()
                        && tab == StudioTab::Land
                        && self.is_flat(cx, terrain);
                    match self.tool {
                        Some(tool) => {
                            // A short panel (as the editor starts, under
                            // the Explorer) leaves it to the name's hover
                            // and the status bar, which says it too.
                            if roomy(ui) {
                                hint(ui, tool.hint());
                            }
                            self.tool_settings(ui, cx, terrain, tool, &mut actions);
                        }
                        // Flat land: the panel's own button to make a
                        // landscape, not only the bar's Generate.
                        None if flat => {
                            hint(ui, tr("This terrain is flat. Make a landscape to start from, or shape it by hand with a brush in the bar."));
                            let palette = theme::palette(ui.ctx());
                            if ui
                                .add(widgets::button(
                                    Role::Primary,
                                    Some(TerrainTool::Generate.icon()),
                                    tr("Generate a landscape"),
                                    &palette,
                                ))
                                .on_hover_text(TerrainTool::Generate.hint())
                                .clicked()
                            {
                                self.pick(Some(TerrainTool::Generate));
                            }
                        }
                        // The Plants and Water steps' own buttons are
                        // below.
                        None if matches!(
                            tab,
                            StudioTab::Ground | StudioTab::Plants | StudioTab::Water
                        ) => {}
                        None => {
                            hint(ui, tab.pick_hint());
                            hint(
                                ui,
                                tr("The steps and their tools are in the bar along the bottom of the Scene View."),
                            );
                        }
                    }
                    match tab {
                        StudioTab::Land => {
                            self.tiles_section(ui, cx.world, terrain, &mut actions);
                            self.view_section(ui);
                            self.data_section(ui, cx.world, terrain, &mut actions);
                        }
                        StudioTab::Ground => {
                            let painting =
                                matches!(self.tool, Some(TerrainTool::Paint | TerrainTool::Auto));
                            if self.tool.is_none() {
                                self.paint_ground_card(ui);
                            }
                            self.layers_section(ui, cx, terrain, painting, &mut actions);
                            self.view_section(ui);
                        }
                        // In the order people work: add grass and
                        // plants, change or take away what's there, then
                        // the automatic planting (coordinator 12:08Z).
                        StudioTab::Plants => {
                            self.add_plants_card(ui, &mut actions);
                            self.grass_section(ui, cx, terrain, &mut actions);
                            self.fix_plants_card(ui, cx, &mut actions);
                            // Folded until the terrain has biomes or rules,
                            // and open while one of them is selected.
                            let world = cx.world;
                            let used = !biomes(world, terrain).is_empty()
                                || !scatter_rules(world, terrain).is_empty();
                            let picked = cx.selected.is_some_and(|id| {
                                biome_of(world, id).is_some()
                                    || world.get(id).map(|i| i.class())
                                        == Some(ClassName::ScatterRule)
                            });
                            section_forced(ui, tr("Plant automatically"), used, picked, |ui| {
                                hint(
                                    ui,
                                    tr("Let the terrain plant itself by height, slope and area."),
                                );
                                self.biomes_section(ui, cx, terrain, &mut actions);
                                self.scatter_section(ui, cx, terrain, &mut actions);
                            });
                            self.view_section(ui);
                        }
                        // Rivers, lakes and the coast in one place: the
                        // ways to add water, what's there, then its look
                        // (2026-12-29 review).
                        StudioTab::Water => {
                            self.water_step(ui, cx, terrain, &mut actions);
                            hint(ui, tr("Roads are in Transport, on the left."));
                            self.view_section(ui);
                        }
                    }
                });
            });
        actions
    }

    /// The settings of the tool picked.
    fn tool_settings(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        terrain: InstanceId,
        tool: TerrainTool,
        actions: &mut Vec<TerrainAction>,
    ) {
        match tool {
            TerrainTool::Raise => self.brush_settings(ui, None),
            TerrainTool::Smooth => self.brush_settings(ui, None),
            TerrainTool::Flatten => self.flatten_settings(ui),
            TerrainTool::Grade => self.grade_settings(ui),
            TerrainTool::River => self.river_settings(ui, cx.world, terrain),
            TerrainTool::Mouth => self.mouth_settings(ui),
            TerrainTool::Coast => self.coast_settings(ui, cx.world, terrain),
            TerrainTool::Sculpt => self.sculpt_settings(ui),
            TerrainTool::Stamp => self.stamp_settings(ui, actions),
            TerrainTool::Noise => self.noise_settings(ui),
            TerrainTool::Holes => self.brush_settings(ui, None),
            TerrainTool::Paint => self.paint_settings(ui, cx.world, terrain),
            TerrainTool::Grass => self.grass_brush_settings(ui, cx, terrain, actions),
            TerrainTool::Water => self.water_brush_settings(ui, cx.world, terrain),
            TerrainTool::Auto => self.auto_settings(ui, cx.world, terrain, actions),
            TerrainTool::Generate => self.generate_settings(ui, cx, terrain, actions),
            TerrainTool::Erode => self.erosion_settings(ui, actions),
            TerrainTool::Masks => self.mask_settings(ui),
        }
        self.water_look_hint(ui, cx.world, terrain, tool, actions);
    }

    fn header(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        target: Option<InstanceId>,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        let all = terrains(cx.world);
        // With one terrain there's nothing to pick: New goes on the title
        // row, which saves a row for the settings at the top of Properties.
        let one = all.len() == 1;
        let mut new_terrain = false;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(theme::with_icon(icons::MOUNTAINS, tr("Terrain Studio")))
                    .family(theme::heading_family())
                    .color(palette.text_strong),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.tool.is_some() {
                    if widgets::icon_button(ui, icons::X, tr("Put the tool down (Esc)"), false)
                        .clicked()
                    {
                        self.pick(None);
                    }
                } else if self.shown
                    && widgets::icon_button(ui, icons::X, tr("Close the Terrain Studio"), false)
                        .clicked()
                {
                    self.shown = false;
                }
                if one {
                    new_terrain |= new_button(ui, &palette);
                }
            });
        });
        if !all.is_empty() && !one {
            ui.horizontal(|ui| {
                let name = |id: InstanceId| cx.world.get(id).map_or("?", |i| i.name()).to_owned();
                let mut chosen = target;
                egui::ComboBox::from_id_salt("terrain target")
                    .selected_text(target.map(name).unwrap_or_default())
                    .width(ui.available_width() - 70.0)
                    .show_ui(ui, |ui| {
                        for &id in &all {
                            ui.selectable_value(&mut chosen, Some(id), name(id));
                        }
                    });
                if chosen != target
                    && let Some(id) = chosen
                {
                    self.target = Some(id);
                    actions.push(TerrainAction::Target(id));
                }
                new_terrain |= new_button(ui, &palette);
            });
        }
        if new_terrain {
            let size = self.new_terrain;
            actions.push(TerrainAction::Create {
                width: size.width,
                length: size.length,
                height: size.height,
                samples: size.samples,
            });
        }
    }

    /// The terrain's size, height and samples, in one small line (in the
    /// Land step's size section; until 2026-12-29 under the picker on
    /// every step).
    pub(super) fn size_line(ui: &mut egui::Ui, world: &World, target: InstanceId) {
        let palette = theme::palette(ui.ctx());
        if let (Some(instance), Some(data)) = (world.get(target), world.terrain(target))
            && let Some(size) = instance.property("Size").and_then(Value::as_vector3)
        {
            let (x, z) = data.size();
            ui.label(
                egui::RichText::new(format!(
                    "{} × {} units, {} tall · {x} × {z} samples · {:.2} units apart",
                    size.x,
                    size.z,
                    size.y,
                    size.x / (x - 1) as f32
                ))
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
            );
        }
    }

    fn empty_state(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
        let palette = theme::palette(ui.ctx());
        ui.add_space(12.0);
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("No terrain yet"))
                    .family(theme::heading_family())
                    .color(palette.text_strong),
            );
            ui.label(
                egui::RichText::new(tr(
                    "A terrain is ground you can sculpt, paint and generate: hills, \
                     mountains, islands. Its size is under the button.",
                ))
                .color(palette.text_secondary),
            );
            ui.add_space(6.0);
            // The button first, then its size: in a new project the scene's
            // settings under the studio left only the sizes on screen
            // (2026-12-29 beginner's pass).
            let size = self.new_terrain;
            if ui
                .add(widgets::button(
                    Role::Primary,
                    Some(icons::PLUS),
                    tr("Create terrain"),
                    &palette,
                ))
                .clicked()
            {
                actions.push(TerrainAction::Create {
                    width: size.width,
                    length: size.length,
                    height: size.height,
                    samples: size.samples,
                });
                self.pick(Some(TerrainTool::Generate));
            }
            ui.add_space(6.0);
            self.size_controls(ui);
        });
    }

    /// Width, length, height and resolution of a new (or regenerated) terrain.
    fn size_controls(&mut self, ui: &mut egui::Ui) {
        let size = &mut self.new_terrain;
        responsive::form(ui, "terrain size", |ui| {
            field_number(
                ui,
                tr("Width"),
                &mut size.width,
                NewTerrain::default().width,
            );
            ui.add(units(&mut size.width, 16.0..=16384.0));
            ui.end_row();
            field_number(
                ui,
                tr("Length"),
                &mut size.length,
                NewTerrain::default().length,
            );
            ui.add(units(&mut size.length, 16.0..=16384.0));
            ui.end_row();
            field_number(
                ui,
                tr("Height range"),
                &mut size.height,
                NewTerrain::default().height,
            );
            ui.add(units(&mut size.height, 4.0..=4096.0));
            ui.end_row();
            field_reset(
                ui,
                tr("Resolution"),
                &mut size.samples,
                NewTerrain::default().samples,
            );
            egui::ComboBox::from_id_salt("terrain resolution")
                .selected_text(format!("{0} × {0}", size.samples))
                .show_ui(ui, |ui| {
                    for samples in RESOLUTIONS {
                        ui.selectable_value(
                            &mut size.samples,
                            samples,
                            format!("{samples} × {samples}"),
                        );
                    }
                });
            ui.end_row();
        });
        let samples = size.samples * size.samples;
        // Heights (4 bytes) and paint (8), plus the copies undo keeps.
        let megabytes = (samples * 12) as f32 / (1024.0 * 1024.0);
        let spacing = size.width / (size.samples - 1) as f32;
        let palette = theme::palette(ui.ctx());
        let mut note = tr_args(
            "{spacing} units between samples, about {megabytes} MB.",
            &[
                ("spacing", &format!("{:.2}", spacing)),
                ("megabytes", &format!("{:.1}", megabytes)),
            ],
        );
        if size.samples > 1025 {
            note.push_str(" Large: generating and eroding take a while.");
        }
        ui.label(
            egui::RichText::new(note)
                .size(theme::type_scale::SMALL)
                .color(if size.samples > 1025 {
                    palette.warning
                } else {
                    palette.text_weak
                }),
        );
    }

    /// Which step is shown, then the held tool's name, over its options.
    fn heading(&mut self, ui: &mut egui::Ui, tab: StudioTab) {
        let palette = theme::palette(ui.ctx());
        let step = egui::RichText::new(format!("{} {} {}", tab.number(), tab.icon(), tab.label()))
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak);
        let Some(tool) = self.tool else {
            ui.label(step);
            return;
        };
        // One row, the tool's name and then its step, so a short panel
        // keeps its room for the settings.
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(theme::with_icon(tool.icon(), tool.label()))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            )
            .on_hover_text(tool.hint());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(step);
            });
        });
    }

    /// A running job's progress, and a waiting preview's Apply and Cancel.
    fn status(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
        let palette = theme::palette(ui.ctx());
        if let Some(job) = &self.job {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("{}…", job.label));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(widgets::button(Role::Ghost, None, tr("Cancel"), &palette))
                            .clicked()
                        {
                            actions.push(TerrainAction::CancelJob);
                        }
                    });
                });
                ui.add(egui::ProgressBar::new(job.job.progress()).show_percentage());
            });
        }
        let mut comparing = false;
        // A new landscape's own buttons are under the panel instead.
        let footer = self.tool == Some(TerrainTool::Generate);
        if let Some(preview) = self.preview.as_ref().filter(|p| p.erosion || !footer) {
            card(ui, |ui| {
                ui.label(
                    egui::RichText::new(theme::with_icon(icons::EYE, tr("Previewing")))
                        .family(theme::medium_family())
                        .color(palette.accent),
                );
                ui.label(
                    egui::RichText::new(format!(
                        "{}. The terrain isn't changed until you apply it.",
                        preview.label
                    ))
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_secondary),
                );
                responsive::toolbar(ui, |ui| {
                    if ui
                        .add(widgets::button(
                            Role::Primary,
                            Some(icons::CHECK),
                            tr("Apply"),
                            &palette,
                        ))
                        .clicked()
                    {
                        actions.push(TerrainAction::ApplyPreview);
                    }
                    if ui
                        .add(widgets::button(
                            Role::Secondary,
                            None,
                            tr("Cancel"),
                            &palette,
                        ))
                        .clicked()
                    {
                        actions.push(TerrainAction::CancelPreview);
                    }
                    let compare = ui
                        .add(widgets::button(
                            Role::Ghost,
                            Some(icons::SCALES),
                            tr("Hold to compare"),
                            &palette,
                        ))
                        .on_hover_text(tr("Shows the terrain as it is now while held."));
                    comparing = compare.is_pointer_button_down_on();
                });
            });
        }
        if !footer {
            self.comparing = comparing;
        }
    }
}

/// A collapsible group, like the Properties panel's.
pub(crate) fn section(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    section_open(ui, title, true, body);
}

/// A titled part inside a section: its name and one line on what it's for.
pub(crate) fn sub_section(
    ui: &mut egui::Ui,
    title: &str,
    about: &str,
    body: impl FnOnce(&mut egui::Ui),
) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(6.0);
    ui.label(
        egui::RichText::new(title)
            .family(theme::medium_family())
            .color(palette.text_strong),
    );
    hint(ui, about);
    body(ui);
}

/// A [`section`] folded until it's first opened.
pub(crate) fn section_folded(ui: &mut egui::Ui, title: &str, body: impl FnOnce(&mut egui::Ui)) {
    section_open(ui, title, false, body);
}

fn section_open(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    section_forced(ui, title, open, false, body);
}

/// A [`section`] open to start as `open` says, and held open while
/// `force` is true (something in it is selected).
fn section_forced(
    ui: &mut egui::Ui,
    title: &str,
    open: bool,
    force: bool,
    body: impl FnOnce(&mut egui::Ui),
) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(4.0);
    widgets::divider(ui);
    egui::CollapsingHeader::new(
        egui::RichText::new(title)
            .family(theme::medium_family())
            .color(palette.text_secondary),
    )
    .id_salt(("terrain section", title))
    .default_open(open)
    .open(force.then_some(true))
    .icon(widgets::chevron)
    .show_unindented(ui, body);
}

impl TerrainStudio {
    /// The Plants step's way to the plants already there, one at a time or
    /// an area's worth (Paul 2026-12-29: click a plant to edit it, and take
    /// plants away from an area). The same two are in the step's bar.
    fn fix_plants_card(
        &mut self,
        ui: &mut egui::Ui,
        cx: &StudioContext,
        actions: &mut Vec<TerrainAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("Plants already there"))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
            let row = |ui: &mut egui::Ui, icon: &str, label: &str, about: &str| {
                let clicked = ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icon),
                        label,
                        &palette,
                    ))
                    .clicked();
                hint(ui, about);
                clicked
            };
            if row(
                ui,
                icons::CURSOR_CLICK,
                tr("Select plants"),
                tr(
                    "Click a tree, bush or rock in the Scene View: drag it to move it, change it in Properties, or press Delete.",
                ),
            ) {
                actions.push(TerrainAction::SelectPlants);
            }
            if row(
                ui,
                icons::SELECTION,
                tr("Remove an area"),
                tr("Drag a box over the plants to take away, then press Delete."),
            ) {
                actions.push(TerrainAction::BoxPlants);
            }
            if self.plants_box.is_some() {
                // What the box takes, all of it to start.
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(tr("Take:")).color(palette.text_secondary));
                    ui.checkbox(&mut self.remove.trees, tr("Trees and bushes"));
                    ui.checkbox(&mut self.remove.rocks, tr("Rocks"));
                    ui.checkbox(&mut self.remove.grass, tr("Grass"));
                });
                if let Some(holds) = &cx.area_holds {
                    let row = ui.horizontal_wrapped(|ui| {
                        ui.label(egui::RichText::new(holds).color(palette.text));
                        if ui
                            .add(widgets::button(
                                Role::Secondary,
                                Some(icons::TRASH),
                                tr("Delete"),
                                &palette,
                            ))
                            .on_hover_text(tr("Take them away (Delete). Undo puts them back."))
                            .clicked()
                        {
                            actions.push(TerrainAction::DeletePlants);
                        }
                    });
                    // A box just drawn: its line is scrolled to, as the
                    // panel is short beside the selected plants' own.
                    if self.held_box.as_deref() != Some(holds.as_str()) {
                        row.response.scroll_to_me(None);
                        self.held_box = Some(holds.clone());
                    }
                } else {
                    self.held_box = None;
                }
            }
            hint(
                ui,
                tr("Right-click grass in the Scene View to remove or thin it there."),
            );
        });
    }

    /// The Plants step's ways to put plants down: one tree or bush from
    /// the Place panel, or many at once with the Scatter pane's brush.
    /// Grass is the section below.
    fn add_plants_card(&mut self, ui: &mut egui::Ui, actions: &mut Vec<TerrainAction>) {
        let palette = theme::palette(ui.ctx());
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("Add plants"))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::TREE),
                    tr("Plant a tree or bush"),
                    &palette,
                ))
                .on_hover_text(tr("Pick one in the Place panel's Plants, then click the ground."))
                .clicked()
            {
                actions.push(TerrainAction::PlantOne);
            }
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::PAINT_BRUSH_BROAD),
                    tr("Paint many plants"),
                    &palette,
                ))
                .on_hover_text(tr("Pick plants in the Scatter pane, then paint them over the ground."))
                .clicked()
            {
                actions.push(TerrainAction::PaintPlants);
            }
        });
    }

    /// The Ground step's two ways to paint, as the Plants and Water steps
    /// have their own buttons in the panel (coordinator 17:10Z: not a hint
    /// that sends people to the bar).
    fn paint_ground_card(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let mut picked = None;
        card(ui, |ui| {
            ui.label(
                egui::RichText::new(tr("Paint the ground"))
                    .family(theme::medium_family())
                    .color(palette.text_strong),
            );
            for (tool, label) in [
                (TerrainTool::Paint, tr("Paint by hand")),
                (
                    TerrainTool::Auto,
                    tr("Paint automatically by slope and height"),
                ),
            ] {
                to_edge(ui, |ui| {
                    if ui
                        .add(widgets::button(
                            Role::Secondary,
                            Some(tool.icon()),
                            label,
                            &palette,
                        ))
                        .on_hover_text(tool.hint())
                        .clicked()
                    {
                        picked = Some(tool);
                    }
                });
            }
        });
        if picked.is_some() {
            self.pick(picked);
        }
    }

    /// Whether `terrain` is flat, with no shape yet (looked at again every
    /// half second, as a big terrain has millions of samples).
    fn is_flat(&mut self, cx: &StudioContext, terrain: InstanceId) -> bool {
        if let Some((id, at, flat)) = self.flat
            && id == terrain
            && (cx.time - at).abs() < 0.5
        {
            return flat;
        }
        let flat = cx.world.terrain(terrain).is_some_and(|data| {
            let heights = data.heights();
            let first = heights.first().copied().unwrap_or(0.0);
            heights.iter().all(|&height| (height - first).abs() < 1e-5)
        });
        self.flat = Some((terrain, cx.time, flat));
        flat
    }
}

/// The header's + New: true when clicked.
fn new_button(ui: &mut egui::Ui, palette: &theme::Palette) -> bool {
    ui.add(widgets::button(
        Role::Ghost,
        Some(icons::PLUS),
        tr("New"),
        palette,
    ))
    .on_hover_text(tr("Make another terrain"))
    .clicked()
}

/// Whether `ui` shows enough of the panel for the Land step's two rows of
/// pictures and its tool's hint: in the panel's short place as the editor
/// starts (under the Explorer, about 380 points) the sliders wouldn't
/// show under them (2026-12-29 review).
pub(super) fn roomy(ui: &egui::Ui) -> bool {
    ui.clip_rect().height() >= ROOMY
}

/// Points of panel that are [`roomy`].
const ROOMY: f32 = 600.0;

/// A quiet box around related controls.
/// `body` kept to the room left before the panel's edge, so a checkbox or
/// label in a form's value column wraps there rather than running off it
/// (a form's columns can be wider than the panel).
pub(crate) fn to_edge<R>(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui) -> R) -> R {
    // Never wider than it already is: in a card, widening it would push
    // the card's frame past the panel and every row under it with it.
    let room = ui.clip_rect().right().min(ui.max_rect().right()) - ui.cursor().left();
    ui.scope(|ui| {
        if room.is_finite() && room > 40.0 {
            ui.set_max_width(room);
        }
        // A grid's cells are rows, where text runs on unless told to wrap.
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        body(ui)
    })
    .inner
}

pub(crate) fn card(ui: &mut egui::Ui, body: impl FnOnce(&mut egui::Ui)) {
    let palette = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(6)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            body(ui);
        });
    ui.add_space(4.0);
}

pub(crate) fn hint(ui: &mut egui::Ui, text: &str) {
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(text)
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
    );
}

/// A name in a settings grid's left column.
pub(crate) fn field(ui: &mut egui::Ui, name: &str) -> egui::Response {
    let palette = theme::palette(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(name).color(palette.text_secondary)).extend())
}

/// [`field`] with ↺ after it while `value` differs from `start`, what the
/// setting starts with (`widgets::name_with_reset`).
pub(crate) fn field_reset<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut T,
    start: T,
) -> egui::Response {
    crate::widgets::name_with_reset(ui, name, value, &start, None)
}

/// [`field_reset`] for a number, saying on hover what it starts at.
pub(crate) fn field_number<N: PartialEq + Clone + egui::emath::Numeric>(
    ui: &mut egui::Ui,
    name: &str,
    value: &mut N,
    start: N,
) -> egui::Response {
    crate::widgets::number_name_with_reset(ui, name, value, start)
}

/// [`field_reset`] for a row of two numbers (a smallest and largest): ↺
/// sets both back.
pub(crate) fn field_pair<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    name: &str,
    low: &mut T,
    high: &mut T,
    start: (T, T),
) -> egui::Response {
    let mut both = (*low, *high);
    let response = crate::widgets::name_with_reset(ui, name, &mut both, &start, None);
    (*low, *high) = both;
    response
}

/// The name of a row that shows `instance`'s `property`, with ↺ after it
/// while the property differs from what a new one of its class starts
/// with. Returns that starting value when ↺ was clicked, for the caller to
/// set.
pub(crate) fn field_property(
    ui: &mut egui::Ui,
    name: &str,
    instance: &axcenity_core::Instance,
    property: &'static str,
) -> Option<Value> {
    field_properties(ui, name, instance, &[property])
        .pop()
        .map(|(_, value)| value)
}

/// [`field_property`] for a row that shows several properties, such as a
/// low and high pair: ↺ shows while any of them differs from its class
/// default and gives back every one's starting value.
pub(crate) fn field_properties(
    ui: &mut egui::Ui,
    name: &str,
    instance: &axcenity_core::Instance,
    properties: &[&'static str],
) -> Vec<(&'static str, Value)> {
    let defaults = instance.class().default_properties();
    let starts: Vec<(&'static str, Value)> = properties
        .iter()
        .filter_map(|property| {
            defaults
                .iter()
                .find(|(had, _)| had == property)
                .map(|(_, value)| (*property, value.clone()))
        })
        .collect();
    if starts.is_empty() {
        field(ui, name);
        return Vec::new();
    }
    let mut values: Vec<Value> = starts
        .iter()
        .map(|(property, start)| {
            instance
                .property(property)
                .cloned()
                .unwrap_or(start.clone())
        })
        .collect();
    let start_values: Vec<Value> = starts.iter().map(|(_, value)| value.clone()).collect();
    let text = match start_values.as_slice() {
        [only] => crate::properties::default_text(only),
        _ => None,
    };
    if crate::widgets::name_with_reset(ui, name, &mut values, &start_values, text.as_deref())
        .changed()
    {
        starts
    } else {
        Vec::new()
    }
}

/// A number of units, dragged or typed.
fn units(value: &mut f32, range: std::ops::RangeInclusive<f32>) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .range(range)
        .speed(0.5)
        .max_decimals(2)
        .suffix(" units")
}

/// A seed from the clock: different each time, any number allowed.
pub fn random_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64);
    axcenity_terrain::noise::mix(nanos) % 1_000_000
}

#[cfg(test)]
mod tests;
