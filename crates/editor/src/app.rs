//! The editor window: a menu bar, the ribbon with its tabs, and dockable
//! panels (`layout.rs`): by default the Explorer and Properties on the
//! right, the Console and Assets along the bottom, and the Scene (the 3D
//! viewport) filling the rest.
//!
//! Play runs the game on a copy of the world (see `play.rs`). While it
//! plays, every panel shows that copy. Only the Properties panel can change
//! it (the game's scripts see those changes); everything else is read-only.
//! Stop drops the copy.
//!
//! Open scripts get tabs at the top of the Scene View; clicking the Scene
//! View's own tab shows the viewport again.
//!
//! Where to change behavior:
//! - `app.rs` — the frame, saved settings, and the dock shell
//! - `session.rs` — open, close, Play, Stop, and the unsaved-changes prompt
//! - `edits.rs` — selection, tools, property and style edits, undo
//! - `tree_ops.rs` — insert, duplicate, delete, reparent
//! - `chrome.rs` — menu bar, ribbon, panels, shortcuts
//! - `commands.rs` — the Console panel and what typed commands do
//! - `files.rs` — save, scripts, import, and files changed outside the editor
//! - `assets.rs` — Assets panel drops, prefabs, and imported files
//! - `asset_fixes.rs` — the Asset Check scan and its fixes
//! - `advisor.rs` — the Performance Advisor's analysis, its fixes and the Play test it watches
//! - `assistant.rs` — the Assistant panel: chatting with an AI model that uses the MCP tools; its models are `assistant_settings.rs`

mod advisor;
mod animation_list;
mod animator_inspector;
mod annotations;
mod architectural_materials;
mod asset_fixes;
mod asset_libraries;
mod asset_refs;
mod assets;
pub(crate) mod back_to_wall;
mod bulbs;
mod assistant;
mod assistant_settings;
mod autorecover;
mod awning_canvas;
mod curtain_cloth;
mod behavior_trees;
mod block_undo;
mod bookmarks;
mod branding;
mod built_in_materials;
mod cameras;
mod character_round_trip;
mod character_studio;
mod character_workspace;
mod chrome;
mod coins;
mod title_screen;
mod game_result;
mod clearances;
mod collab_trust;
mod collision_groups;
mod command_palette;
mod commands;
mod constraint_tool;
mod controls_ui;
mod copy_array;
mod copy_drag;
mod culvert_soil;
mod custom_materials;
mod data_tables;
mod dev_console;
mod dialogues;
mod documents;
mod door_details;
mod door_styles;
mod garage_doors;
mod glass_finishes;
mod opening_grilles;
mod drop_to_surface;
mod edit_characters;
mod edits;
mod effect_tab;
mod engine;
mod environment;
mod exact;
mod face_tools;
mod fewer_points;
mod files;
mod find_in_scripts;
mod fit_to_face;
mod flip;
mod floating;
mod fold;
mod game_menu_kit;
mod game_tests;
mod game_window;
mod graphics_benchmark;
mod guides;
mod headset_play;
pub(crate) mod import_presets;
mod input_settings;
mod lane_lines;
mod layers;
mod layouts;
mod levels;
mod lights;
mod lip_sync;
mod luau_checks;
mod material_dropper;
mod material_files;
mod material_picker;
mod material_reach;
mod material_tab;
pub(crate) mod mcp;
mod measure;
mod mixer;
mod model_studio;
mod movie;
mod native_menu;
mod nav_overlay;
mod next_step;
mod nothing_under;
mod open;
mod openers;
mod opening_canopies;
#[cfg(test)]
mod opening_canopies_tests;
mod opening_surrounds;
#[cfg(test)]
mod opening_surrounds_tests;
mod opening_tops;
#[cfg(test)]
mod opening_tops_tests;
mod option_pictures;
mod organize;
mod overlaps;
mod panorama;
mod people_history;
mod phases;
mod photo_match;
mod plan_pick;
mod plan_tool_icons;
mod plant_selection;
mod play_warm_up;
#[cfg(test)]
mod play_warm_up_tests;
mod plugins;
mod prefabs;
mod probe_bake;
mod probe_fill;
mod probes;
mod project_materials;
mod project_upgrade;
mod point_keys;
mod road_changes;
mod road_ground;
mod road_join_drag;
mod road_route;
mod road_route_ground;
mod road_ghost;
mod road_stops_across;
mod road_laying;
mod road_reshape;
mod road_segments;
mod pull;
mod quantities;
mod review_kit;
mod roadside_materials;
mod roof_coverings;
mod roof_trim_rows;
mod plan_vents;
mod save_template;
mod scatter_pane;
mod search;
mod sections;
mod sequencer;
mod session;
pub(crate) mod settings;
mod shaping;
mod status_bar;
mod inside_cutaway;
mod quick_house_menu;
mod quick_houses;
mod studios;
mod style_pictures;
mod update_scripts;
mod variants;

mod bake_breakable;
mod bake_meshes;
mod breakable;
mod buildings;
mod cloud_account;
mod collab_conflicts;
mod collab_handoff;
mod collab_project;
mod collab_repo;
mod collab_repo_ui;
mod collab_setup;
pub(crate) mod debris;
mod export_model;
#[cfg(test)]
mod export_model_tests;
mod floor_plan_panel;
mod floor_plan_underlay;
#[cfg(test)]
mod floor_plan_underlay_tests;
mod floor_plans;
mod group_mesh;
mod inventory;
pub(crate) mod edge_weeds;
pub(crate) mod hedge;
pub(crate) mod ivy;
mod physics_drop;
mod plan_drawing;
mod plan_drawn_roofs;
mod stair_pictures;
mod stair_styles;
// Stair handles and railings at creation.
mod new_railings;
mod stair_handles;
mod plan_elevations;
mod plan_ghost;
mod place_building;
mod place_debris;
mod place_lights;
mod place_vehicles;
mod place_parts;
mod place_plants;
mod place_browser;
mod place_furniture;
mod plan_gutters;
mod plan_gutter_pieces;
mod plan_materials;
mod quick_tiles;
mod plan_presets;
mod plan_print;
mod plan_sheet;
mod porch_options;
mod wall_fixtures;
mod building_lamps;
mod enemy_fighter;
mod player_health_bar;
mod ceiling_lights;
mod bay_windows;
mod balconies;
mod intersections;
mod road_kinds;
mod road_panel;
mod road_pick;
mod road_pictures;
mod road_preview;
pub(crate) mod ribbon_pictures;
mod roads;
mod sketches;
mod sky;
mod solid;
mod spline_content;
mod splines;
mod station_place;
mod street_kit;
mod surface_brush;
mod tags;
pub(crate) mod team;
mod team_audit;
mod team_board;
mod team_chat;
mod team_history;
mod team_panel;
mod terrain;
mod terrain_objects;
mod terrain_paths;
mod terrain_pill;
mod texture_set;
mod to_terrain;
mod tool_panel;
mod toolbox;
mod tree_ops;
mod trees;
mod utility_line;
mod transit_ferry;
mod transit_ferry_bar;
mod transit_loose_train;
mod transit_land;
mod transit_lines;
mod transit_pill;
mod transit_steps;
mod transit_station_card;
mod transit_train_card;
mod transit_voices;
mod vehicles;
mod wall_finishes;
pub(crate) use organize::{PUT_BACK_FLAG, put_back_from_command_line};
pub(crate) use trees::{GROW_FLAG as GROW_TREES_FLAG, grow_trees_from_command_line};
pub(crate) use terrain::built_in_crown;
mod ui_graphs;
mod ui_links;
mod ui_selection;
mod undo_budget;
mod undo_target;
mod update_install;
mod updates;
mod version_history;
mod voice_settings;
pub(crate) use breakable::{already_breakable, can_make_breakable};
pub(crate) use fit_to_face::prefab_fits;
pub(crate) use debris::debris_model_in_memory;
pub(crate) use place_plants::{garden_plant_key, garden_plant_parts};
pub(crate) use road_panel::{KIND_TILES_SHOWN, carries_traffic, kind_tile, kind_tiles};
pub(crate) use roads::{preset_hint as road_preset_hint, preset_label as road_preset_label};
pub(crate) use roads::{road_of, track_join_for};
pub(crate) use version_history::local_when;
mod scene_pill;
mod viewport_bar;
mod wake_log;
pub(crate) mod wear_decals;
mod welcome;

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use axcenity_assets::Assets;
use axcenity_blocks::{BlockScript, translate};
use axcenity_core::{ClassName, Color3, InstanceId, PartType, Value, Vector3, World};
use axcenity_project::ScriptFile;
use axcenity_scene::{TerrainCache, orientation_from_rotation};
use axcenity_script::CameraState;
use eframe::egui;

use crate::angular;
use crate::animation::{AnimationStudio, StudioAction};
use crate::asset_browser::{AssetBrowser, AssetPayload, BrowserAction, Picking};
use crate::asset_check::AssetCheck;
use crate::autocomplete;
use crate::behavior_tree::BehaviorTreeStudio;
use crate::block_editor;
use crate::build_tools::{self, BuildSettings, PanelScene, ToolAction};
use crate::color_palette;
use crate::console::Console;
use crate::data_table::DataTableStudio;
use crate::dialog;
use crate::dialogue_editor::DialogueStudio;
use crate::explorer::{self, Action, Explorer};
use crate::gizmo::{Modes, Pose, Snap, Tool};
use crate::history::{self, Field, History, Move, Place};
use crate::import_dialog::ImportDialog;
use crate::layout::{self, Layout, Pane};
use crate::loading::{self, Loading};
use crate::output::Output;
use crate::play::window::{GameWindow, PlayWindow};
use crate::play::{self, Crash, GameKeys, Play, PlaySettings};
use crate::profiler::Profiler;
use crate::properties::{self, Edit};
use crate::rebuild::{EngineSource, Rebuilds};
use crate::relaunch::Handoff;
use crate::ribbon::{self, RibbonButton};
use crate::ribbon_tabs::{RibbonGroup, RibbonTabs};
use crate::scripts::{self, ScriptTabs};
use crate::shortcuts;
use crate::side_warnings::{self, WarningCache};
use crate::start::{self, Brand, ProjectLink, StartAction, StartScreen};
use crate::style_panel::{self, StyleEdit};
use crate::terrain_studio::TerrainStudio;
use crate::theme::{self, Appearance, filled_icons, icons};
use crate::toast::{self, Toasts};
use crate::toolbox_panel::ToolboxPanel;
use crate::tree::{self, Insertable};
use crate::ui_designer::{DesignerAction, DesignerScene, GraphPane, UiDesigner};
use crate::ui_handles::{CssEdit, UiDragEdit, apply_css_edits};
use crate::viewport::{
    self, DragEdit, DragKind, OverlayToggles, ViewMode, Viewport, ViewportOutput, ViewportScene,
};
use crate::watcher::Watcher;
use crate::widgets;
use crate::window_frame;
use eframe::egui_wgpu::RenderState;

/// The hover text of Import…, in the File menu and the ribbon.
const IMPORT_HOVER: &str = "Import models (.gltf, .glb, .fbx, .obj, or USD, converted to .glb), images, sounds and prefabs. A \
    model opens the Import dialog and is inserted at the camera's focus point; images and \
    sounds are copied into the project's assets and reported in the Console. You can also \
    drop files onto the editor.";

/// During Play, after a long pause (such as dragging the window), don't jump
/// the game ahead by the whole pause; treat the frame as at most this long.
/// The same cap as the player's.
const MAX_FRAME_SECONDS: f64 = 0.1;
/// How many frames the loading screen stays up after a project opens, at
/// the least: then it stays while the world's meshes and textures are
/// still on their way to the GPU, and until frames come quickly (see
/// `app/session.rs`).
const FINISHING_FRAMES: u64 = 2;
/// The longest the loading screen waits for the world's meshes and
/// textures and for frames to settle, in seconds: what's still on its way
/// after that arrives in the open editor (drawn white, or not yet drawn,
/// until it does).
const FINISHING_LIMIT: f32 = 60.0;
/// After the last input, frames keep coming at the display's rate for this
/// long (see [`EditorApp::keep_frames_steady`]).
const STEADY_FRAME_SECONDS: f64 = 1.0;
/// A frame this long after the last one, when none was asked for, means
/// something woke an idle editor (see [`EditorApp::keep_frames_steady`]).
const WAKE_GAP_SECONDS: f64 = 0.2;
/// A frame the steady grid makes wait at least this long was ready early:
/// the grid, not the scene, set when it's shown.
const HELD_AT_LEAST: Duration = Duration::from_micros(500);
pub struct EditorApp {
    /// The open project's Instances, or an empty world when none is open.
    world: World,
    project: Option<OpenProject>,
    /// The open project's models, loaded as MeshParts are drawn, and shared
    /// with Play's physics. Has none when no project is open.
    assets: Assets,
    /// What the edit world's SplineMeshes and SplineScatters made (Phase
    /// 74), made again as their splines change (`generate_frame`).
    generators: axcenity_procedural::Generators,
    /// Fractures whose pieces are out of date (destruction D2).
    fracture_refresh: breakable::FractureRefresh,
    /// A Physics Drop of the selection, while one runs (`app/physics_drop.rs`).
    physics_drop: physics_drop::PhysicsDrop,
    /// The Instance shown in Properties and given handles. The last of [`selection`](Self::selection).
    selected: Option<InstanceId>,
    /// Every selected Instance, in the order they were added. The viewport and
    /// Explorer highlight all of them. Ctrl toggles; Shift extends.
    selection: Vec<InstanceId>,
    /// The plants selected on terrains, beside `selection`
    /// (`app/plant_selection.rs`).
    plants: plant_selection::PlantSelection,
    /// Background work shown on the status bar (V22), set at the end of
    /// each frame by `place_busy`.
    status_busy: Option<toast::Busy>,
    /// What was selected lately, newest first, for the empty Properties
    /// panel, and the world it was selected in (another world's ids mean
    /// nothing here).
    recent_selections: (u64, Vec<InstanceId>),
    /// The LOD Inspector's preview: this MeshPart drawn at this level.
    lod_preview: Option<(InstanceId, usize)>,
    /// File > Version History (its timeline, checkpoints, restores and
    /// backups), and the same window after a restore.
    version_history: version_history::VersionHistory,
    /// File ▸ Input…: the project's input map.
    input_settings: input_settings::InputWindow,
    /// Shape ▸ Build ▸ Collision Groups.
    collision_groups: collision_groups::CollisionGroupsWindow,
    /// Debug › Animator Inspector… (AP6).
    animator_inspector: animator_inspector::AnimatorInspector,
    /// Where the main window is, in physical pixels, for dropping a panel
    /// back onto it.
    main_window_pixels: Option<egui::Rect>,
    /// A panel to put back in the main window, from a tab's menu.
    pending_main_dock: Option<Pane>,
    /// The Scene's tab was closed while the dock was out being drawn; the
    /// welcome page takes its place once it's back (`Layout::close_scene`).
    pending_close_scene: bool,
    /// Opening the Scene was requested from inside a pane (such as the welcome
    /// page) while `self.layout.dock` was swapped out for drawing.
    pending_open_scene: bool,
    /// The editor's icon, for panel windows' title bars and taskbar buttons.
    window_icon: Option<std::sync::Arc<egui::IconData>>,
    /// The New Custom Material window's form, while it's open.
    custom_material: Option<custom_materials::CustomMaterialForm>,
    /// Modal dialog for choosing multi-material vs single-material overwrite
    /// when grouping textured or multi-material parts as a mesh.
    group_mesh_dialog: Option<group_mesh::GroupMeshDialog>,
    /// Universal search's window (Ctrl+K, and the command palette and
    /// Quick Open, Phase 70), its index of providers and rows
    /// (`app/search.rs`), whether it was open last frame, Find in Scripts,
    /// and an asset's references.
    palette: crate::command_palette::Palette,
    search: search::SearchIndex,
    palette_was_open: bool,
    find: crate::find_in_scripts::FindWindow,
    references: Option<asset_refs::ReferencesWindow>,
    /// Move into Folders… or Put Back… for texture maps, asking first
    /// (`app/organize.rs`), and the Assets panel generation Put Back… was
    /// last worked out for.
    maps_prompt: Option<organize::MapsPrompt>,
    put_back_checked: Option<u64>,
    /// Every change made to `world` since it was opened, for undo and redo.
    /// It also knows whether the world is as saved.
    history: History,
    /// The Collaborate session this editor is in, if any (`app/team.rs`).
    team: Option<team::Team>,
    /// A session to start once the project opens (`--team-host`,
    /// `--team-join`).
    team_start: Option<team::TeamStart>,
    /// Settings > This project > Branding's previews.
    branding_previews: branding::Previews,
    /// The Collaborate panel's own state (`app/team_panel.rs`).
    team_panel: team_panel::TeamPanel,
    /// The open project's Git remote: automatic checkpoints and uploads
    /// (`app/collab_repo.rs`).
    repo: collab_repo::ProjectRepo,
    /// File > Axcenity Account…: the axcenity.com sign-in and cloud sync
    /// (`app/cloud_account.rs`).
    cloud: cloud_account::CloudUi,
    /// The tool picked in the toolbar, and its snapping settings. Both are
    /// preferences, so they stay when another project is opened.
    tool: Tool,
    snap: Snap,
    /// Particle bursts for the viewport's next frame: `Emit` calls from
    /// scripts during Play, and the Emission tool's Burst.
    pending_emits: Vec<(InstanceId, u32)>,
    /// The Move, Resize and Rotate tools' axes, directions and pivot, and
    /// the other building tools' settings. Preferences, like `snap`.
    modes: Modes,
    /// When true, the viewport handles edit the selected part's or Model's
    /// pivot (`PivotOffset`) without moving the geometry.
    edit_pivot: bool,
    build: BuildSettings,
    /// Something waiting for an answer to "Save changes?".
    asking: Option<Discard>,
    /// An older project waiting for "Upgrade this project?".
    upgrade_prompt: Option<project_upgrade::UpgradePrompt>,
    /// Update Scripts' plan, waiting for "Update".
    update_scripts_prompt: Option<axcenity_project::ScriptUpdatePlan>,
    /// Set once closing has been allowed, so the window's close request
    /// isn't stopped again.
    closing: bool,
    explorer: Explorer,
    /// The Console's log.
    output: Output,
    /// The Console's command line. Its history is saved between runs.
    console: Console,
    /// A line typed into the Console, run once the dock is drawn.
    pending_command: Option<String>,
    // Boxed (52 KB), like `animation`: debug-build tests copy `EditorApp`
    // on the stack.
    viewport: Box<Viewport>,
    /// Original stylesheet contents for the current viewport drag; CSS edit
    /// spans remain relative to this text while the pointer moves.
    ui_drag_baselines: HashMap<String, String>,
    /// The window title last sent to the window, to send it again only when it changes.
    shown_title: String,
    /// When the last input or wake-up came (egui's clock), for steady frame pacing.
    last_active_at: Option<f64>,
    /// When the last frame was drawn, and whether it asked for another.
    frame_pace: Option<(f64, bool)>,
    /// When the next steady frame is due to be presented (see [`EditorApp::pace_frame`]).
    next_present: Option<Instant>,
    /// Whether a frame waits for the display to show the last one before
    /// it starts (see [`EditorApp::pace_display`]).
    display_pace: DisplayPace,
    /// `AXCENITY_WAKE_LOG`: timed wakes from the idle pace, each frame logged.
    wake_log: Option<wake_log::WakeLog>,
    /// The parts the viewport drag under way has moved, for Join Surfaces.
    dragged_parts: Vec<InstanceId>,
    /// The drag under way's last values, for a Ctrl+drag copy
    /// (`copy_drag.rs`).
    last_drag: Option<crate::viewport::DragEdit>,
    /// The game, while Play is on. `world` stays as it was before Play.
    play: Option<Play>,
    /// The thread reading Play's character as the project opened
    /// (`play_warm_up.rs`): its models' `MeshId`s once done.
    play_warm_up: Option<std::thread::JoinHandle<Vec<String>>>,
    /// Play's clients and emulated network (Phase 64 and 67), kept until
    /// the editor closes.
    play_settings: PlaySettings,
    /// Where Play shows the game (the ribbon's Play menu), remembered
    /// between runs (`play/window.rs`).
    play_window: PlayWindow,
    /// Whether Play draws with the graphics settings the built game starts
    /// with on this computer (the Play menu's "Game's graphics settings",
    /// on by default), so its frame rate is the game's, rather than the
    /// editor's own settings.
    play_game_graphics: bool,
    /// Those settings, worked out when Play started.
    play_graphics: Option<axcenity_render::GraphicsSettings>,
    /// The game's own window while this Play shows in one.
    game_window: Option<GameWindow>,
    /// The game window's keyboard from its last frame, for the next game
    /// frame.
    game_window_keys: Option<play::window::WindowKeys>,
    /// The Scene View is being drawn into the game's own window, which
    /// shows only the game (`scene_pane`).
    drawing_game_window: bool,
    /// The VR headset being looked for, for Play to start in it
    /// (`app/headset_play.rs`).
    headset_start: Option<headset_play::HeadsetStart>,
    /// The VR headset the game is played in, with its own graphics device
    /// and renderer, while this Play is in one.
    headset: Option<Box<headset_play::HeadsetGame>>,
    /// What the headset's controllers did, as the game's gamepad, for the
    /// next game frame.
    headset_pads: Vec<axcenity_core::input::InputEvent>,
    /// The Scene View's renderer was let go for the headset's, and is
    /// to be made again.
    headset_took_renderer: bool,
    /// The debugger's watch expressions (roadmap G6).
    watches: crate::watches::Watches,
    /// A button clicked in the viewport, delivered on the next Play frame.
    pending_ui_activation: Option<InstanceId>,
    /// `MouseEnter`, `MouseLeave` and buttons' sounds from the viewport,
    /// for the next Play frame.
    pending_ui_events: Vec<axcenity_ui::UiEvent>,
    /// Key presses for the game UI's focus, taken out of egui's input
    /// during Play (`take_nav_keys`) and used before the next game frame.
    nav_keys: Vec<axcenity_ui::NavKey>,
    /// The game's input from the viewport (the mouse) and from keys the
    /// game UI took, for the next game frame.
    pending_game_input: Vec<axcenity_core::input::InputEvent>,
    /// Turns the controllers' input into the game UI's focus moves.
    pad_nav: axcenity_ui::PadNavigation,
    /// Game controllers, opened the first time a game frame runs.
    gamepads: Option<axcenity_ui::Gamepads>,
    /// A TextBox the player is typing in during Play.
    focused_text: Option<InstanceId>,
    /// The line being typed in the game's chat during Play (`/`, Phase 67).
    chat_typing: Option<String>,
    /// The F9 Game Console during Play (Phase 71).
    dev: dev_console::DevPlay,
    pending_focus_lost: Option<InstanceId>,
    /// UI layout warnings already shown, so a PageLayout problem is not
    /// repeated every frame.
    ui_warnings: Vec<String>,
    /// When the last Play frame ran, to measure how much game time passed.
    last_frame: Option<Instant>,
    /// Pause was pressed and Play hasn't paused since, so the pause it
    /// makes says so in Output.
    pause_pressed: bool,
    /// Play is paused between frames: Pause was pressed and a whole frame
    /// went by without a script running a line (a world with no scripts,
    /// or with all of them waiting), so the game holds still there.
    frame_paused: bool,
    /// Step Over from a pause between frames: one frame runs, then Play
    /// pauses again.
    frame_step: bool,
    /// Turns keyboard events into key presses for LocalScripts during Play.
    game_keys: GameKeys,
    /// What Play's frames cost, for the Profiler panel.
    profiler: Profiler,
    /// The viewport's last frame, edit or Play, for the AI's
    /// `render_stats`.
    last_drawn: Option<mcp::LastDrawn>,
    /// The Mixer panel's meters, mute and solo.
    mixer: crate::mixer::Mixer,
    /// The Tests panel's tree and the run going now (Phase 53).
    game_tests: crate::game_tests::GameTests,
    /// The editor's Lua plugins, their dock tabs and saved settings (Phase 54).
    plugins: crate::plugins::Plugins,
    /// Whether opening a project starts cooking its textures (roadmap L2).
    /// Only the real editor does; tests open projects without.
    cook_textures: bool,
    /// The open project's texture cooking, while it runs.
    cooker: Option<crate::cooking::Cooker>,
    /// The last asset check, for the Asset Check panel.
    asset_check: AssetCheck,
    /// The Performance Advisor's last analysis and the Play test it
    /// watches (`app/advisor.rs`).
    advisor: crate::advisor::Advisor,
    /// The Tags panel's rename box.
    tags: crate::tags::TagsPanel,
    /// The Layers panel (R16.2), this person's view of the data layers
    /// (`.axcenity/layers.json`), and what that hides and locks.
    layers: crate::layers::LayersPanel,
    layer_view: crate::layers::LayerView,
    layer_sets: crate::layers::LayerSets,
    /// The Team Board: the project's tasks (`app/team_board.rs`).
    team_board: team_board::TeamBoard,
    /// Each script's uses of APIs from the other side, for the warning badges.
    warnings: WarningCache,
    /// The open script tabs, and whether the viewport or a script is shown.
    tabs: ScriptTabs,
    /// luau-lsp's checks of the open code tabs (G4 stage 2).
    luau: luau_checks::LuauChecks,
    /// A Script waiting for an answer to "Delete script?".
    confirm_delete: Option<InstanceId>,
    /// A script that is a file in its service, dragged onto an object,
    /// while "Attach it?" is asked: the script and the object.
    confirm_attach: Option<(InstanceId, InstanceId)>,
    /// A sky image waiting for "Use this sky?" to be answered (`app/sky.rs`).
    confirm_sky: Option<String>,
    /// The Levels panel's typing and the level it acts on (`app/levels.rs`).
    levels_panel: crate::levels::LevelsPanel,
    /// Your own floor plan presets and the tools' picks of them
    /// (`app/plan_presets.rs`).
    plan_presets: plan_presets::PlanPresets,
    /// The look new doors and windows take, picked in the Place panel.
    new_looks: place_building::NewLooks,
    /// Play starts in the start level, whichever level is open (the Levels
    /// panel's Play from Start Level).
    play_from_start: bool,
    /// Bake Probes was clicked: the bake starts on the next frame.
    bake_probes_asked: bool,
    /// `AXCENITY_BAKE_PROBES=1`: once the project is open, its textures
    /// in and a few frames drawn, Bake Probes; once that's done, save and
    /// close (`probe_bake::BakeAndClose`).
    bake_and_close: probe_bake::BakeAndClose,
    /// The probe bake in progress, a little each frame
    /// (`app/probe_bake.rs`).
    probe_bake: Option<Box<probe_bake::ProbeBake>>,
    /// File > Build Game running in the background (`app/files/export.rs`).
    build_job: Option<Box<crate::build_game::job::BuildJob>>,
    /// File > Build Game's window (closing it leaves a build going, in the
    /// status bar).
    build_window: files::BuildWindow,
    /// File ▸ Export as Model's window (`app/export_model.rs`).
    export_model: export_model::ExportModelWindow,
    /// Drawings laid under floor plans, read once (`floor_plan_underlay.rs`).
    underlays: floor_plan_underlay::UnderlayState,
    /// The Play menu's Play in Browser: its build, then the page it serves
    /// (`app/files/play_in_browser.rs`).
    browser_play: files::BrowserPlay,
    /// The baked LightProbeVolumes out of date, as of a history revision
    /// (`app/probes.rs`).
    stale_light_probes: Option<((u64, bool), Vec<InstanceId>)>,
    /// The Constraint tool, while it's on (`app/constraint_tool.rs`).
    constraint_tool: Option<constraint_tool::ConstraintTool>,
    /// The Measure tool, while it's on (`app/measure.rs`).
    measure_tool: Option<measure::MeasureTool>,
    /// A road point being dragged, held as one step with its ground.
    road_drag: Option<road_ground::RoadDrag>,
    /// A route to another road's end worked out and shown, not yet built
    /// (`app/road_route.rs`).
    route_preview: Option<road_route::RoutePreview>,
    /// Ground offered and placed for legs too steep to draw on the ground
    /// as it is (`app/road_route_ground.rs`).
    leg_shaping: road_route_ground::LegShaping,
    /// Selected Spline points being moved by the arrow keys, until the
    /// keys stop (`app/point_keys.rs`).
    point_nudge: Option<point_keys::PointNudge>,
    /// Properties changes to roads, waiting to settle (`app/road_changes.rs`).
    road_edit: Option<road_changes::RoadEdit>,
    /// The selected stretches of the Spline being edited, by their start
    /// points (`road_segments.rs`).
    spline_segments: Vec<InstanceId>,
    /// The Pull tool, while it's on (`app/pull.rs`).
    pull_tool: Option<pull::PullTool>,
    /// A solid being made or changed from a sketch, until it's kept or
    /// taken back (`app/shaping.rs`).
    shaping: Option<shaping::Shaping>,
    /// The frame each tool menu was last wanted on, so one closed over
    /// the Scene view comes back when its tool starts again
    /// (`app/tool_panel.rs`).
    tool_menus_wanted: HashMap<Pane, u64>,
    /// The frame Properties was last drawn on: while it shows, a tool's
    /// options are at its top instead of over the Scene view
    /// (`app/tool_panel.rs`, [`EditorApp::tool_options_section`]).
    properties_drawn: u64,
    /// Where the folded right column's strip is, this frame
    /// (`app/fold.rs`); nothing while it isn't folded.
    fold_strip: egui::Rect,
    /// The folded tab slid out last, drawn while it slides back.
    fold_last: Option<Pane>,
    /// The Offset tool or Sweep Around, while one is on
    /// (`app/face_tools.rs`).
    face_tool: Option<face_tools::FaceTool>,
    /// A Duplicate whose copies may be moved and made into an array
    /// (`app/copy_array.rs`).
    copy_run: Option<copy_array::CopyRun>,
    /// The Guide or Angle Guide tool, while one is on (`app/guides.rs`).
    guide_tool: Option<crate::viewport::guide_tool::GuideToolKind>,
    /// The Draw Road tool, while it's on, and what it draws
    /// (`app/roads.rs`).
    road_tool: Option<axcenity_procedural::PathPreset>,
    /// The Draw Hedge tool, while it's on, and the hedge it draws
    /// (`app/hedge.rs`): drawn with the Draw Road tool's drawing.
    hedge_tool: Option<axcenity_procedural::hedge::HedgeLook>,
    /// The street selected's "Move it clear" offer, and what it was
    /// worked out for (`app/road_stops_across.rs`).
    stops_clear: Option<(u64, Option<road_stops_across::ClearOffer>)>,
    /// The last road kind and the last railway kind drawn, which the
    /// Transport tabs' Road and Railway buttons start with (the kinds are
    /// picked in the tool's options since 2026-12-29).
    last_path_kinds: [axcenity_procedural::PathPreset; 2],
    /// The Place panel's search, group and recent pieces
    /// (`app/place_browser.rs`).
    place: place_browser::PlaceBrowser,
    /// The piece armed in the Place panel, while one is: its ghost follows
    /// the mouse over the Scene view and a click places it.
    placing: Option<place_browser::Placing>,
    /// The Utility line tool's roads while it's on (`app/utility_line.rs`).
    utility_line: Option<Vec<crate::viewport::utility_line::RoadSide>>,
    /// The Lines panel's Add stops and the edited line's route as the
    /// Scene view draws it (`app/transit_lines.rs`).
    transit: transit_lines::TransitLines,
    /// The road the Draw Road tool is laying as it's drawn (its
    /// TerrainPath), while more legs may come.
    laying_road: Option<InstanceId>,
    /// Where the drawing laying it began, and the road it carries on.
    laying_run: Option<roads::LayingRun>,
    /// The road tool's ghost being made on its own thread
    /// (`app/road_ghost.rs`).
    road_ghost_job: road_ghost::RoadGhostJob,
    /// The ground a let go road point's road leaves, being put back on a
    /// thread of its own (`road_ground::GroundJob`).
    ground_job: Option<road_ground::GroundJob>,
    /// The ground the worlds kept by undo steps still need put back.
    ground_owed: road_ground::Owed,
    /// Whether this test lays roads in the background, as the editor does
    /// (`road_laying`).
    lay_roads_in_tests: bool,
    /// The options the next road is drawn with (the Roads panel).
    road_options: road_panel::RoadOptions,
    /// A junction clicked in the Scene view that has no Intersection yet
    /// (`app/intersections.rs`), and the intersection settings copied.
    picked_junction: Option<axcenity_procedural::intersections::Junction>,
    copied_intersection: Option<Vec<(&'static str, Value)>>,
    /// The junction last shown, by the world's revision and the
    /// Intersection selected, as working it out reads every road.
    /// A junction's corner handle being dragged (`app/intersections.rs`).
    corner_drag: Option<intersections::CornerDrag>,
    /// The handles on the shown junction's corners, this frame.
    corner_handles: Vec<axcenity_plugins::Handle>,
    junction_cache: Option<(
        u64,
        Option<InstanceId>,
        Option<axcenity_procedural::intersections::Junction>,
    )>,
    /// The Roads panel's 3D picture of the next road (`app/road_preview.rs`).
    road_preview: road_preview::RoadPreview,
    /// The user's own road kinds and the project's (`app/road_kinds.rs`),
    /// the one the Roads panel's options are of, its Name and picture
    /// dialog while it's open, the one asked to be deleted, and the one
    /// whose roads may be updated after a change.
    road_kinds: road_kinds::RoadKinds,
    road_kind: Option<String>,
    /// The surface look of the road whose options were copied (or picked
    /// with Alt+click), for roads drawn while the options are still those.
    road_variant: Option<(road_panel::RoadOptions, String)>,
    road_kind_draft: Option<road_kinds::KindDraft>,
    road_kind_deleting: Option<String>,
    road_kind_update: Option<String>,
    /// How the Draw Road tool draws: its mode and snaps (the Roads panel).
    road_draw: road_panel::RoadDrawSettings,
    /// The roads in the edited world that the Draw Road tool snaps to.
    road_lines: road_panel::RoadLines,
    /// The selected road's painted lines, and the stretches of them picked
    /// (`app/lane_lines.rs`).
    lane_lines: lane_lines::LanePicker,
    /// The Clearances overlay's marks, while it's on (`app/clearances.rs`).
    clearances: Option<clearances::ClearanceCache>,
    /// How the Scene view is cut open (Model > Measure > Section), if it
    /// is. Not saved: a project always opens whole.
    section: Option<crate::viewport::section::SectionCut>,
    /// The cut placing something inside made ([`inside_cutaway`]).
    inside_cut: Option<inside_cutaway::InsideCut>,
    /// The Quantities panel's tab, scope and takeoff (`app/quantities.rs`).
    quantities: quantities::QuantitiesPanel,
    /// The Variant being recorded in the Layers panel (`app/variants.rs`).
    variant_recording: Option<variants::Recording>,
    /// A model file waiting for its objects to be chosen.
    importing: Option<ImportDialog>,
    /// Model files imported together, waiting for the dialog to be free.
    import_queue: VecDeque<PathBuf>,
    /// Converted `.glb` copies waiting for (or in) the Import dialog, and
    /// the file each was converted from (`app/files/convert.rs`).
    converted: HashMap<PathBuf, PathBuf>,
    /// The theme, accent, density and motion, picked in Settings. Saved between runs.
    appearance: Appearance,
    /// The Settings window.
    settings: settings::SettingsWindow,
    /// Confirmations such as "Saved", in the bottom-right corner.
    toasts: Toasts,
    /// The logo images, loaded on the first frame (they need the egui context).
    brand: Option<Brand>,
    /// The project being read in the background, if one is (see `loading.rs`).
    loading: Option<Loading>,
    /// The frame (egui's count) the loading screen goes at, after a
    /// project opened. Frames, not calls: egui may draw a frame twice.
    cover_until: Option<u64>,
    /// Whether that load took long enough to show its screen; if not, the
    /// cover is only the background (until it's been up for
    /// [`loading::GRACE`] itself).
    cover_shown: bool,
    /// When the cover went up, and the most meshes and textures it has
    /// seen on their way to the GPU at once (its count's total).
    cover_started: Option<Instant>,
    cover_uploads: usize,
    /// Whether frames have come quickly since: the cover stays until they
    /// do, so the editor answers as soon as it's gone.
    cover_settling: loading::Settling,
    /// Projects opened lately, newest first, for the start screen. Saved between runs.
    recent: Vec<ProjectLink>,
    /// The script tabs closed last in each project, for the welcome page.
    recent_tabs: welcome::RecentTabs,
    /// The editor tabs' start screens: what each edited lately, per
    /// project, and the objects found for them (`app/openers.rs`).
    openers: openers::Openers,
    /// The start screen's thumbnails, search and dialogs.
    start: StartScreen,
    /// The project's picture being drawn on its thread, if one was asked for.
    thumbnail: Option<crate::thumbnail::PictureJob>,
    /// The project's built-in trees being brought up to date on their
    /// thread, if they are (`trees::refresh_old_trees`).
    tree_refresh: Option<std::sync::mpsc::Receiver<trees::TreeRefresh>>,
    /// Set when a thumbnail should be taken at the end of this frame. True
    /// inside means the project closes once it's saved.
    thumbnail_wanted: Option<bool>,
    /// File > Export > 360° Panorama…: asked for, and being drawn.
    panorama: panorama::Panorama,
    /// File > Import > Match Photo…: the photo, its lines and its Camera.
    photo_match: photo_match::PhotoMatch,
    /// Where the viewport was drawn last frame, to crop the thumbnail to.
    viewport_rect: Option<egui::Rect>,
    /// True while Help > About is open.
    about_open: bool,
    /// The system menu bar on macOS (`native_menu.rs`).
    native_menu: native_menu::NativeMenu,
    /// True while Help > Learn is open over the project.
    learn_open: bool,
    /// A Sound being listened to from the Properties panel, outside Play.
    sound_preview: Option<axcenity_audio::AudioEngine>,
    /// The Assets panel, which shares the bottom of the window with Output.
    // Boxed (25 KB), like `animation`.
    asset_browser: Box<AssetBrowser>,
    /// The Depot tab's Browse list (`toolbox_panel.rs`, its actions
    /// `app/toolbox.rs`).
    toolbox: ToolboxPanel,
    /// The Depot tab's Downloaded / Imported list (`app/inventory.rs`).
    inventory: crate::asset_inventory::AssetInventory,
    /// Which of the Depot's two lists shows.
    depot_list: inventory::DepotList,
    /// Update checks and their settings (`app/updates.rs`).
    updates: updates::Updates,
    /// The Version Explorer tab (`version_explorer.rs`).
    version_explorer: crate::version_explorer::VersionExplorer,
    /// Models the Toolbox got, waiting for the Import dialog: each file in
    /// the asset directory and the asset key and package it came from.
    toolbox_imports: HashMap<PathBuf, (String, String)>,
    /// The Animation panel's clips, open clip and preview.
    // Boxed: at 47 KB it was a quarter of `EditorApp`, which debug-build
    // tests copy on the stack (two editors in the team tests overflowed it).
    animation: Box<AnimationStudio>,
    /// The Behavior Tree tab and the trees open in it.
    behavior: BehaviorTreeStudio,
    /// The Dialogue tab and the dialogues open in it (Phase 77).
    dialogues: DialogueStudio,
    /// The Data Table tab.
    data_tables: DataTableStudio,
    /// The Material tab.
    // Boxed (23 KB), like `animation`.
    materials: Box<crate::material_editor::MaterialStudio>,
    /// The Sequencer tab and its preview (Phase 51).
    sequencer: crate::sequencer::Sequencer,
    /// The Model Studio tab (Phase 55).
    // Boxed (31 KB), like `animation`.
    model_studio: Box<crate::model_studio::ModelStudio>,
    /// The Object Viewer tab's object (cohesion pass CW5).
    /// Boxed: two worlds of its own would make every `EditorApp` on the
    /// stack much bigger.
    object_viewer: Box<axcenity_editor_tools::object_viewer::ObjectViewer>,
    /// The Tree Studio tab (`tree_studio.rs`).
    tree_studio: Box<crate::tree_studio::TreeStudio>,
    /// The Debris Studio tab (`debris_studio.rs`).
    debris_studio: Box<crate::debris_studio::DebrisStudio>,
    /// The environment Insert ▸ Nature ▸ Rocks and wood makes pieces for,
    /// once picked (`app/debris.rs`; else the scene's own).
    debris_environment: Option<axcenity_procedural::debris::Environment>,
    /// How many pieces of each kind and environment were inserted, so each
    /// insert takes the next variant.
    debris_inserts: HashMap<
        (
            axcenity_procedural::debris::Kind,
            axcenity_procedural::debris::Environment,
        ),
        u32,
    >,
    /// The Effect tab (roadmap R17.3).
    effect_editor: Box<crate::effect_editor::EffectEditor>,
    /// The Character Studio tab (facial animation F6).
    character_studio: Box<crate::character_studio::CharacterStudio>,
    /// The Character Studio workspace, open in place of the start screen
    /// (`docs/research/character-studio.md` CS2), and where it keeps files.
    character_workspace: Option<Box<crate::character_workspace::CharacterWorkspace>>,
    /// Character Studio opening on its thread, with a loading screen.
    character_opening: Option<character_workspace::CharacterOpening>,
    characters_folder: Option<PathBuf>,
    /// Described characters shown in edit mode (OPEN-21).
    edit_characters: Box<edit_characters::EditCharacters>,
    /// The block script whose tab is under the mouse, set as it's drawn:
    /// Ctrl+Z and Ctrl+Y are its then, and the world's keys aren't taken.
    block_tab_pointer: Option<String>,
    /// The floating window with the keyboard, and its tab in use as of its
    /// last frame; `None` while the main window has it (`undo_target.rs`).
    window_focus: Option<(u64, Option<Pane>)>,
    /// Which tab each world step was made from, by step number, and the
    /// newest step number noted (`undo_target.rs`).
    world_step_origins: HashMap<u64, undo_target::WorldStepOrigin>,
    world_steps_seen: u64,
    /// Settings > Saving > Undo memory, in megabytes (`undo_budget.rs`),
    /// and whether the Console has said steps were let go.
    undo_memory_mb: u32,
    undo_budget_said: bool,
    /// The frame (`theme::frame_number`) a Scene View was last drawn in:
    /// the ribbon's scene tools and their keys work only while one shows.
    scene_drawn_pass: Option<u64>,
    /// The UI Designer tab's view of a ScreenGui.
    // Boxed (27 KB), like `animation`.
    ui_designer: Box<UiDesigner>,
    /// The Terrain panel's tools, settings, previews and work under way.
    terrain: TerrainStudio,
    /// The Grade tool's hover and preview (`app/terrain/grading.rs`).
    grade_view: terrain::GradeView,
    /// The River tool's hover and preview (`app/terrain/rivers.rs`).
    river_view: terrain::RiverView,
    /// The Tunnel Mouth tool's hover and preview (`app/terrain/mouths.rs`).
    mouth_view: terrain::MouthView,
    /// The Coast tool's hover and preview (`app/terrain/coasts.rs`).
    coast_view: terrain::CoastView,
    /// Environment Weather Inspector state (custom profiles & surface mask brush).
    weather_ui: crate::weather_inspector::WeatherInspectorState,
    /// The Paint Surfaces brush (scene paint).
    surface_brush: crate::surface_brush::SurfaceBrush,
    /// The Material tool's dropper (`material_dropper.rs`).
    dropper: material_dropper::Dropper,
    /// The material pickers' Favorites, Recent and searches
    /// (`material_picker.rs`).
    material_shelf: material_picker::MaterialShelf,
    /// The Camera the Scene view looks through (`cameras.rs`).
    look_through: Option<cameras::LookThrough>,
    /// Teleport bookmarks of the open project (`app/bookmarks.rs`).
    bookmark_state: bookmarks::BookmarkState,
    /// The environment presets' names and the Properties panel's
    /// Environment presets section (`environment_presets.rs`).
    environment_presets: crate::environment_presets::EnvironmentPresets,
    /// The Scatter pane's palettes, brush and stroke under way.
    scatter: crate::scatter_pane::ScatterPane,
    /// Where the dockable panels are. Saved between runs.
    layout: Layout,
    /// Layouts saved by name (View › Layout).
    saved_layouts: crate::layout::SavedLayouts,
    /// Save Current Layout…, while it's open.
    layout_name: Option<layouts::LayoutName>,
    /// A saved layout picked in the menu, switched to after the menu is drawn.
    pending_layout: Option<String>,
    /// The simple starting layout was offered and answered (saved, so it's
    /// offered once; `app/layouts.rs`).
    simple_layout_answered: bool,
    /// The ribbon's tabs, including the ones people made. Saved between runs.
    ribbon_tabs: RibbonTabs,
    /// View > Light Cones: show every light's reach in the viewport, not
    /// just the selected one's. Saved between runs.
    /// AutoRecover's setting and snapshots (`app/autorecover.rs`).
    autorecover: autorecover::AutoRecover,
    /// Settings > External tools > Blender: the Blender program Edit in
    /// Blender starts, or empty to look for it (`blender.rs`, R15.4).
    blender_path: String,
    /// The Steamworks SDK folder Build Game copies Valve's library from
    /// (Settings > External tools; player-hosted SH5). Yours, never a
    /// project's.
    steam_sdk: String,
    /// Where Save as Template… writes and New Project lists the user's
    /// templates (`app/save_template.rs`).
    templates_folder: Option<PathBuf>,
    /// Save as Template…, while it's open.
    template_draft: Option<save_template::TemplateDraft>,
    /// The world presets the Terrain Studio offers (procedural worlds PW3):
    /// built-in, then the project's, read for the project folder named.
    world_presets: terrain::WorldPresets,
    light_cones: bool,
    /// Viewport > Game UI: draw the game's Screens while editing too.
    game_ui: bool,
    /// Whether the viewport shows the view cube (Playtest > View, View > View
    /// Cube). On unless turned off; saved between runs.
    view_cube: bool,
    /// Whether the viewport shows the wind dial under the view cube
    /// (Viewport > Wind Dial, Playtest > View). On unless turned off; saved
    /// between runs.
    wind_dial: bool,
    /// Whether the viewport bar shows over the Scene View's top left
    /// (`viewport_bar.rs`, Viewport > Viewport Bar). On unless turned off;
    /// saved between runs.
    viewport_bar: bool,
    /// What the viewport bar measures between frames.
    viewport_bar_state: viewport_bar::ViewportBar,
    /// Which of the Scene View's bars are folded into edge buttons, as
    /// saved (`scene_folds`; the live set is in egui's memory).
    scene_folds: String,
    /// Whether the viewport shows the ray tracing badge (Viewport > Ray
    /// Tracing Badge). On unless turned off; saved between runs.
    ray_badge: bool,
    /// Settings > AI connections: MCP clients working in this window
    /// (`mcp/live.rs`).
    ai: mcp::AiConnections,
    /// The Assistant panel: chatting with an AI model (`assistant.rs`).
    assistant: assistant::AssistantUi,
    /// Settings > Asset libraries (`asset_libraries.rs`).
    libraries: asset_libraries::LibrariesUi,
    /// Settings > Voices (`voice_settings.rs`).
    voices: voice_settings::VoicesUi,
    /// Whether the viewport shows the measuring grid (saved between runs).
    grid: bool,
    /// Viewport > Movement Guide: the line, snap points and distance drawn
    /// while parts are moved, resized or turned. Only what's drawn; moving
    /// works the same without it. On unless turned off; saved between runs.
    move_guide: bool,
    /// How solid the grid's lines are, as a multiple of the usual soft look.
    grid_strength: f32,
    /// The user's saved color palettes, shared by every color control.
    colors: color_palette::Handle,
    /// A tab to move into another window, from its right-click menu.
    pending_window_move: Option<(Pane, u64)>,
    /// View overlay toggles (colliders, raycasts, bounds, emitters, the
    /// navigation mesh). Saved between runs. The player never draws them.
    overlays: OverlayToggles,
    /// View > View Mode: the lit scene or a debug view. Not saved between runs.
    view_mode: ViewMode,
    /// The navigation mesh the overlay draws, while it's on.
    nav_mesh: Option<nav_overlay::NavCache>,
    /// This computer's graphics settings (Settings > Graphics), for the
    /// viewport and Play. Saved between runs, never in a project.
    graphics: axcenity_render::GraphicsSettings,
    /// What the GPU can do, read on the first frame that has one.
    capabilities: Option<axcenity_render::Capabilities>,
    /// The graphics adapter, for the About box's diagnostics.
    adapter: Option<String>,
    /// The driver's compiled pipelines kept on disk where the card offers it
    /// (Vulkan), opened before the viewport's renderer is made and saved
    /// when the editor closes (`axcenity_render::pipeline_cache`).
    pipeline_cache: Option<axcenity_render::pipeline_cache::DiskPipelineCache>,
    /// Debug › Graphics Benchmark: its window, a run, and the last report
    /// (saved between runs).
    // Boxed (25 KB), like `animation`.
    benchmark: Box<crate::graphics_benchmark::GraphicsBenchmark>,
    /// The Render Movie window and the movie being rendered (`movie.rs`).
    // Boxed (74 KB), like `animation`.
    movie: Box<crate::movie::MovieWindow>,
    /// Settings > Engine: rebuilding the editor when engine code changes
    /// (a debug editor run from the source tree only; see `engine.rs`).
    rebuilds: Rebuilds,
    /// A handoff written for the rebuilt editor, or for this one again
    /// (Restart now), which `update` starts.
    launching: Option<(PathBuf, engine::LaunchInto)>,
    /// A handoff from the editor this one was relaunched from, with its
    /// folder, applied once its project has opened.
    pending_handoff: Option<(PathBuf, Handoff)>,
}

/// Ribbon buttons that act on the whole app, noted while the ribbon is
/// drawn and acted on after.
#[derive(Default)]
struct RibbonClicks {
    insert: Option<Insertable>,
    insert_script: Option<ClassName>,
    /// Interface ▸ Controls: the ready-made controls menu.
    insert_controls: bool,
    /// Interface ▸ Game Menu: the templates' game menu kit.
    insert_game_menu: bool,
    new_sketch: bool,
    /// Build ▸ Sketch ▸ Pull.
    pull: bool,
    /// Build ▸ Sketch ▸ Line, Rectangle, Circle or Arc: draw on any
    /// surface.
    draw: Option<crate::viewport::sketch::SketchTool>,
    /// Build ▸ Sketch ▸ Offset.
    offset: bool,
    /// Build ▸ Sketch ▸ Flip, the way picked.
    flip: Option<flip::FlipAxis>,
    /// Build ▸ Sketch ▸ Guides: a guide tool picked.
    guide: Option<crate::viewport::guide_tool::GuideToolKind>,
    /// Transport ▸ Roads ▸ Road (or Trains ▸ Railway, Metro ▸ Metro
    /// track): a kind of road to draw picked.
    road: Option<axcenity_procedural::PathPreset>,
    /// Transport ▸ a tab's pieces: the Place panel opened on this shelf.
    place: Option<place_browser::Shelf>,
    /// Build ▸ Sketch ▸ Guides ▸ Delete All Guides.
    delete_guides: bool,
    /// Shape ▸ Measure ▸ Measure.
    measure: bool,
    /// Shape ▸ Measure ▸ Section.
    section: bool,
    /// Shape ▸ Measure ▸ Overlaps.
    check_overlaps: bool,
    /// Shape ▸ Measure ▸ Pin.
    pin: bool,
    /// Model ▸ Measure ▸ Phases.
    phases: bool,
    /// Shape ▸ Measure ▸ Keep as Dimensions.
    keep_dimensions: bool,
    /// Shape ▸ Measure ▸ Review Panel.
    review_kit: bool,
    import: bool,
    /// Shape ▸ Constraints ▸ Weld.
    weld: bool,
    /// Transport ▸ Vehicles ▸ Make Drivable.
    make_drivable: Option<InstanceId>,
    /// Transport ▸ Buses ▸ City Bus: a built-in vehicle, by name.
    vehicle_kind: Option<&'static str>,
    /// Transport ▸ Trains or Metro ▸ a new line of that kind.
    transit_line: Option<axcenity_procedural::transit::Mode>,
    /// Transport ▸ Metro ▸ Metro train.
    metro_train: bool,
    /// Transport ▸ Metro ▸ Station: placed with a click, on double track.
    metro_station: bool,
    /// Transport ▸ Ferries ▸ Ferry route.
    ferry_route: bool,
    /// Shape ▸ Combine: Union, Negate, Intersect or Separate.
    solid: Option<crate::app::solid::SolidAction>,
    /// Shape ▸ Constraints ▸ Constraint: the joint picked, or `Some(None)`
    /// to stop the tool.
    constraint: Option<Option<ClassName>>,
    /// Bake Probes, beside Reflection Probe.
    bake_probes: bool,
    /// Fill with Probes, below Bake Probes (roadmap R18.4).
    fill_probes: bool,
    check_assets: bool,
    play: bool,
    /// The Play menu's pick: where Play shows the game.
    play_in: Option<crate::play::window::PlayWindow>,
    /// Run without a player (roadmap G14).
    run: bool,
    stop: bool,
}

/// Draws each dockable panel for `egui_dock`.
struct DockViewer<'a> {
    app: &'a mut EditorApp,
    render_state: Option<&'a RenderState>,
    /// What happened in the viewport, handled once everything is drawn.
    viewport: &'a mut ViewportOutput,
    /// For script tab titles, which use class colours.
    visuals: egui::Visuals,
    ctx: egui::Context,
    /// The window these panels are in, unless it's the main one.
    floating: Option<u64>,
    /// Where each tab was drawn, for the accent line over the active ones
    /// (`layout/dock_chrome.rs`).
    tab_rects: layout::dock_chrome::TabRects,
}

impl DockViewer<'_> {
    fn draw_pane(&mut self, ui: &mut egui::Ui, pane: Pane) {
        match pane {
            // While the game plays in its own window, the Scene View says so.
            Pane::Scene if self.app.game_window_shown() => self.app.game_window_placeholder(ui),
            // While Play waits for a VR headset or the game is in one, it
            // shows the wait, or what its wearer sees.
            Pane::Scene if self.app.headset_shown() => self.app.headset_pane(ui),
            Pane::Scene => *self.viewport = self.app.scene_pane(ui, self.render_state),
            Pane::Welcome => self.app.welcome_pane(ui),
            Pane::Explorer => self.app.explorer_pane(ui),
            Pane::Properties => self.app.properties_pane(ui),
            Pane::Console => self.app.console_pane(ui),
            Pane::Assets => self.app.assets_pane(ui),
            Pane::Animation => self.app.animation_pane(ui, self.render_state),
            Pane::UiDesigner => self.app.ui_designer_pane(ui, self.render_state),
            Pane::Terrain => self.app.terrain_pane(ui),
            Pane::Scatter => self.app.scatter_pane(ui),
            Pane::Profiler => {
                self.app.profiler.show(ui);
                if let Some((path, line)) = self.app.profiler.take_open() {
                    self.app.open_script(&path, Some(line));
                }
            }
            Pane::Mixer => self.app.mixer_pane(ui),
            Pane::AssetCheck => self.app.asset_check_pane(ui),
            Pane::LodInspector => self.app.lod_inspector_pane(ui),
            Pane::PerformanceAdvisor => self.app.advisor_pane(ui),
            Pane::Assistant => self.app.assistant_pane(ui),
            Pane::BehaviorTree => self.app.behavior_tree_pane(ui),
            Pane::Dialogue => self.app.dialogue_pane(ui),
            Pane::DataTable => self.app.data_table_pane(ui),
            Pane::Material => self.app.material_pane(ui, self.render_state),
            Pane::Tags => self.app.tags_pane(ui),
            Pane::FloorPlan => self.app.floor_plan_pane(ui),
            Pane::ToolOptions => self.app.tool_options_pane(ui),
            Pane::Sketch => self.app.sketch_pane(ui),
            Pane::PhysicsDrop => self.app.physics_drop_pane(ui),
            Pane::Section => self.app.section_pane(ui),
            Pane::LaneLines => self.app.lane_lines_pane(ui),
            Pane::Roads => self.app.road_pane(ui),
            Pane::Place => self.app.place_pane(ui),
            Pane::Lines => self.app.lines_pane(ui),
            Pane::Quantities => self.app.quantities_pane(ui),
            Pane::Layers => self.app.layers_pane(ui),
            Pane::Levels => self.app.levels_pane(ui),
            Pane::Sequencer => self.app.sequencer_pane(ui),
            Pane::Tests => self.app.tests_pane(ui),
            Pane::Plugins => self.app.plugins_pane(ui),
            Pane::ModelStudio => self.app.model_studio_pane(ui, self.render_state),
            Pane::TreeStudio => self.app.tree_studio_pane(ui, self.render_state),
            Pane::DebrisStudio => self.app.debris_studio_pane(ui, self.render_state),
            Pane::ObjectViewer => {
                self.app
                    .object_viewer
                    .ui(ui, self.render_state, &self.app.assets)
            }
            Pane::Effect => self.app.effect_pane(ui, self.render_state),
            Pane::CharacterStudio => self.app.character_studio_pane(ui, self.render_state),
            Pane::Toolbox => self.app.depot_pane(ui),
            Pane::VersionExplorer => self
                .app
                .version_explorer
                .show(ui, &axcenity_release::BuildInfo::current()),
            Pane::TeamCreate => self.app.team_create_pane(ui),
            Pane::TeamBoard => self.app.team_board_pane(ui),
            Pane::Script(id) => self.app.script_pane(ui, id),
            Pane::Plugin(id) => self.app.plugin_pane(ui, id, self.render_state),
        }
    }
}

/// Runs `add` in a `Ui` whose id depends only on `pane`, so scroll positions,
/// open sections and the like stay with a panel wherever it's docked.
fn in_panel_memory(ui: &mut egui::Ui, pane: Pane, add: impl FnOnce(&mut egui::Ui)) {
    let rect = ui.available_rect_before_wrap();
    let mut body = egui::Ui::new(
        ui.ctx().clone(),
        egui::Id::new(("panel body", pane)),
        egui::UiBuilder::new()
            .layer_id(ui.layer_id())
            .max_rect(rect)
            .layout(*ui.layout()),
    );
    body.set_clip_rect(ui.clip_rect());
    body.set_style(ui.style().clone());
    add(&mut body);
    ui.advance_cursor_after_rect(rect);
}

/// The Console's tab title with how many errors came since it was last
/// shown, in the error colour.
fn console_title(pane: Pane, errors: usize, color: egui::Color32) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    let font = egui::FontId::new(theme::type_scale::BODY - 0.5, theme::medium_family());
    job.append(
        &theme::with_icon(pane.icon(), pane.label()),
        0.0,
        egui::TextFormat {
            font_id: font.clone(),
            // The tab's own colour, idle or active.
            color: egui::Color32::PLACEHOLDER,
            ..Default::default()
        },
    );
    job.append(
        &format!("{} {errors}", icons::WARNING_CIRCLE),
        6.0,
        egui::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.into()
}

impl egui_dock::TabViewer for DockViewer<'_> {
    type Tab = Pane;

    fn title(&mut self, pane: &mut Pane) -> egui::WidgetText {
        match pane {
            Pane::Script(id) => self.app.tabs.title(*id, &self.visuals),
            // New errors while the Console isn't showing: counted on its tab.
            Pane::Console if self.app.output.unseen_errors(&self.ctx) > 0 => {
                let errors = self.app.output.unseen_errors(&self.ctx);
                console_title(*pane, errors, theme::palette(&self.ctx).error)
            }
            Pane::Plugin(id) => egui::RichText::new(theme::with_icon(
                icons::PUZZLE_PIECE,
                &self.app.plugin_pane_title(*id),
            ))
            .family(theme::medium_family())
            .size(theme::type_scale::BODY - 0.5)
            .into(),
            _ => pane.title(),
        }
    }

    fn id(&mut self, pane: &mut Pane) -> egui::Id {
        egui::Id::new(("dock pane", *pane))
    }

    fn ui(&mut self, ui: &mut egui::Ui, pane: &mut Pane) {
        let pane = *pane;
        in_panel_memory(ui, pane, |ui| self.draw_pane(ui, pane));
    }

    /// Everything but the welcome page, which goes by itself once a
    /// document opens.
    fn is_closeable(&self, pane: &Pane) -> bool {
        *pane != Pane::Welcome
    }

    /// A tab's right-click menu: egui_dock's Float and Close, and a way home.
    fn context_menu(&mut self, ui: &mut egui::Ui, pane: &mut Pane, _path: egui_dock::NodePath) {
        if self.floating.is_some() && ui.button("Dock in Main Window").clicked() {
            self.app.pending_main_dock = Some(*pane);
            ui.close();
        }
        if !matches!(pane, Pane::Scene | Pane::Welcome) {
            for (window, name) in self.app.layout.other_windows(self.floating) {
                if ui.button(format!("Move to {name} Window")).clicked() {
                    self.app.pending_window_move = Some((*pane, window));
                    ui.close();
                }
            }
        }
    }
    /// A script tab stays until the app closes its script, after asking
    /// about unsaved changes; then `Layout::sync_scripts` removes it.
    fn on_close(&mut self, pane: &mut Pane) -> egui_dock::tab_viewer::OnCloseResponse {
        if let Pane::Script(id) = pane {
            if let Some(path) = self.app.tabs.path_of(*id).map(str::to_owned) {
                self.app
                    .request_and_go_ahead(&self.ctx, Discard::CloseTab(path));
            }
            return egui_dock::tab_viewer::OnCloseResponse::Ignore;
        }
        if let Pane::Plugin(id) = pane {
            self.app.close_plugin_pane(*id);
        }
        // The welcome page takes the Scene's place (when nothing else is
        // open), which needs the dock back first.
        if *pane == Pane::Scene {
            self.app.pending_close_scene = true;
            return egui_dock::tab_viewer::OnCloseResponse::Ignore;
        }
        egui_dock::tab_viewer::OnCloseResponse::Close
    }

    /// Clicking a tab makes it the one used last: the Scene, or a script.
    fn on_tab_button(&mut self, pane: &mut Pane, response: &egui::Response) {
        self.tab_rects.push((*pane, response.rect));
        if !response.clicked() {
            return;
        }
        match pane {
            Pane::Scene => self.app.tabs.show_world(),
            Pane::Script(id) => self.app.tabs.activate(*id),
            _ => {}
        }
    }

    /// The Scene and the welcome page stay docked in the main window.
    fn allowed_in_windows(&self, pane: &mut Pane) -> bool {
        !matches!(pane, Pane::Scene | Pane::Welcome)
    }

    /// Each panel scrolls its own contents.
    fn scroll_bars(&self, _pane: &Pane) -> [bool; 2] {
        [false, false]
    }

    /// The viewport and scripts go right to the panel's edges.
    fn tab_style_override(
        &self,
        pane: &Pane,
        global: &egui_dock::TabStyle,
    ) -> Option<egui_dock::TabStyle> {
        matches!(pane, Pane::Scene | Pane::Script(_)).then(|| {
            let mut style = global.clone();
            style.tab_body.inner_margin = egui::Margin::ZERO;
            style
        })
    }
}

struct BlockDocument {
    instance: InstanceId,
    path: String,
    script: BlockScript,
    saved: BlockScript,
    highlighted: Option<u64>,
    /// Its own undo and redo, for Ctrl+Z over its tab.
    undo: block_undo::BlockUndo,
}

/// The keys the editor's settings are saved under (see [`EditorApp::load_settings`]).
/// Only read, from saves made before Settings had more than the theme.
const THEME_KEY: &str = "theme";
const APPEARANCE_KEY: &str = "appearance";
const RECENT_KEY: &str = "recent projects";
const BLENDER_KEY: &str = "blender path";
const STEAM_SDK_KEY: &str = "steamworks sdk";
const LAYOUT_KEY: &str = "panel layout";
const RIBBON_TABS_KEY: &str = "ribbon tabs";
const LIGHT_CONES_KEY: &str = "light cones";
const GAME_UI_KEY: &str = "game ui while editing";
const VIEW_CUBE_KEY: &str = "view cube";
const BOX_FILTER_KEY: &str = "box select filter";
const BOX_MODE_KEY: &str = "box select";
const WIND_DIAL_KEY: &str = "wind dial";
const PLAY_WINDOW_KEY: &str = "play window";
/// Whose graphics settings Play draws with: "game" (the default) or "editor".
const PLAY_GRAPHICS_KEY: &str = "play graphics";
const RAY_BADGE_KEY: &str = "ray tracing badge";
const AI_CONNECTIONS_KEY: &str = "ai connections";
/// The most an AI client may do (`read`, `edit` or `full`).
const AI_MOST_MODE_KEY: &str = "ai connections most mode";
/// Whether AI clients' `--allow-import` folders are used (`on`/`off`).
const AI_IMPORTS_KEY: &str = "ai connections imports";
/// The Assistant panel's models (JSON, without keys), the one in use and
/// what it may do.
const ASSISTANT_MODELS_KEY: &str = "assistant models";
const ASSISTANT_ACTIVE_KEY: &str = "assistant active";
const ASSISTANT_MODE_KEY: &str = "assistant mode";
const GRID_KEY: &str = "grid";
/// The Sketch view's paper (`Paper::key`).
const SKETCH_PAPER_KEY: &str = "sketch paper";
const VIEWPORT_BAR_KEY: &str = "viewport bar";
const MOVE_GUIDE_KEY: &str = "movement guide";
/// Settings > Units: the unit lengths are shown in (`LengthUnit::key`).
const LENGTHS_KEY: &str = "lengths";
/// What the Movement Guide toggle does, for its menu item and Settings row.
/// What Viewport > Ray Tracing Badge and its setting say on hover.
const RAY_BADGE_HINT: &str = "The badge in the viewport's corner that says which ray traced \
    effects are drawing and how many items rays see. Off hides it, even when a restart is due.";
const MOVE_GUIDE_HINT: &str = "While a part is moved, resized or turned: the line along the \
    change, the snap points near it and how far it has gone. Off, moving, snapping and the \
    handles work the same; only the guide isn't drawn.";
/// What Viewport > Viewport Bar and its setting say on hover.
const VIEWPORT_BAR_HINT: &str = "The bar at the viewport's top left: the camera's speed, grid \
    snap, Shaded or Wireframe, and frames a second with draw calls.";
/// What Viewport > Wind Dial, its ribbon button and its setting say on hover.
pub(crate) const WIND_DIAL_HINT: &str = "The dial under the view cube that shows the world's \
    wind (Workspace GlobalWind) on the ground: drag the way it should blow, farther out for \
    stronger. Grass, trees, particles, rain and snow all follow it.";
const GRID_STRENGTH_KEY: &str = "grid strength";
const COLOR_PALETTES_KEY: &str = "color palettes";
const DEFAULT_GRID_STRENGTH: f32 = 1.0;
pub(crate) const MIN_GRID_STRENGTH: f32 = 0.25;
pub(crate) const MAX_GRID_STRENGTH: f32 = 2.5;
const OVERLAY_COLLIDERS_KEY: &str = "overlay colliders";
const OVERLAY_RAYCASTS_KEY: &str = "overlay raycasts";
const OVERLAY_BOUNDS_KEY: &str = "overlay bounds";
const OVERLAY_EMITTERS_KEY: &str = "overlay emitters";
const OVERLAY_NAV_MESH_KEY: &str = "overlay nav mesh";
const OVERLAY_AGENT_PATHS_KEY: &str = "overlay agent paths";
const OVERLAY_CONSTRAINTS_KEY: &str = "overlay constraints";
const OVERLAY_CONTACTS_KEY: &str = "overlay contacts";
const OVERLAY_BODIES_KEY: &str = "overlay bodies";
const OVERLAY_WATER_KEY: &str = "overlay water";
const OVERLAY_STREAMING_KEY: &str = "overlay streaming";
const STREAM_EDITING_KEY: &str = "stream while editing";
const OVERLAY_LIGHT_PROBES_KEY: &str = "overlay light probes";
const OVERLAY_SKELETONS_KEY: &str = "overlay skeletons";
const OVERLAY_CLEARANCES_KEY: &str = "overlay clearances";
const CONSOLE_HISTORY_KEY: &str = "console history";
/// The graphics settings, as JSON.
const GRAPHICS_KEY: &str = "graphics";
/// eframe's own key for the window's size and position. eframe still reads
/// it at startup with `persist_window` off, so `save` blanks it.
const WINDOW_KEY: &str = "window";

/// Something that throws unsaved changes away, so it has to ask first if
/// there are any.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Discard {
    Quit,
    OpenAnother,
    /// Opening a project folder in place: a tutorial's sample from Help >
    /// Learn, or a recent project from the welcome page.
    OpenSample(PathBuf),
    /// Closing the tab of the script at this path.
    CloseTab(String),
    /// Going back to the start screen.
    CloseProject,
    /// File > New Project…: back to the start screen, asking for the new one.
    NewProject,
    /// Opening a level from the Levels panel (`None`: the start level).
    OpenLevel(Option<String>),
    /// Closing for the updater to install an update or roll back
    /// (`app/update_install.rs`).
    Update(axcenity_updater::apply::Action),
}

/// The answers to "Save changes?".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Save,
    DontSave,
    Cancel,
}

/// The shortcut keys pressed this frame.
#[derive(Default)]
struct Keys {
    undo: bool,
    redo: bool,
    tool: Option<Tool>,
    /// Escape with nothing left to put down: the selection clears.
    clear: bool,
    /// M: anchor the selected parts, or let them go.
    anchor: bool,
    /// Enter, which extends with the Angular tool.
    toggle: bool,
    rename: bool,
    duplicate: bool,
    delete: bool,
    /// End: drop the selection onto the surface below.
    drop_to_surface: bool,
    /// `,` and `.`: the degrees to turn the piece being placed, or the
    /// selection.
    turn: f64,
}

/// What the editor remembers about the open project.
struct OpenProject {
    name: String,
    /// The start level's name (the manifest's `start_level`), in `world.json`.
    start_level: String,
    /// The level being edited, from `levels/`; `None` for the start level
    /// (Phase 48). Saving writes its Workspace there.
    level: Option<String>,
    show_splash: bool,
    /// Whether built games have the F9 Game Console (File > Build
    /// Game, Phase 71).
    developer_console: bool,
    /// Whether built games start with the ray traced look on GPUs that can
    /// ray trace (File > Build Game, runtime lighting parity RL2).
    ray_traced_by_default: bool,
    /// Whether built games are played in a VR headset (File > Build Game;
    /// VR play, VR8).
    vr: axcenity_project::VrSupport,
    /// How built games' loading screen goes (File > Build Game).
    loading_screen: axcenity_project::LoadingScreen,
    /// The game's icon and banner (Settings > This project > Branding).
    branding: axcenity_project::branding::Branding,
    /// The actions and their bindings (`input.json`, the Input window).
    input_map: axcenity_core::input::InputMap,
    /// The relay and Steam settings as typed (Settings > This project).
    multiplayer: settings::MultiplayerDraft,
    /// Settings > Security: the project's `shield.json` (Shield Phase 9).
    security: settings::SecurityState,
    folder: PathBuf,
    stylesheets: Vec<axcenity_ui::Stylesheet>,
    /// Each stylesheet's text as last read or written, by path, to tell the
    /// editor's own saves from changes made elsewhere.
    stylesheet_texts: HashMap<String, String>,
    /// Its server scripts, sorted by path, with each file's text as last
    /// read or written. Play reads their files again, for the newest code.
    scripts: Vec<ScriptFile>,
    block_scripts: Vec<BlockDocument>,
    /// The code files of scripts inside objects (G2; a script's
    /// `SourceFile`), by path, with each file's text as last read or
    /// written. Copies share a file, so these have no Instance of their
    /// own: the world says which scripts use each.
    object_files: BTreeMap<String, String>,
    /// Each ScreenGui's UI Event Graph, as edited (see `app/ui_graphs.rs`).
    ui_graphs: Vec<ui_graphs::UiGraphDocument>,
    /// Blocks switched to Code, by the code file's path, with the code they
    /// became: switched back with that code unchanged, they come back as
    /// they were (loose blocks and where each stack was).
    remembered_blocks: HashMap<String, (String, BlockScript)>,
    /// Notices files changed by other programs.
    watcher: Watcher,
    /// Changed files that wait for Stop: the world, scripts and
    /// stylesheets changed during Play.
    after_play: Vec<String>,
    /// The world file's text as last read or written, to tell the editor's
    /// own saves from changes made elsewhere. `None` if it couldn't be read.
    world_text: Option<String>,
    /// True when the world file holds something the editor never loaded:
    /// it was damaged, or changed elsewhere while the world had unsaved
    /// changes. Saving keeps it as `world.backup.json` first.
    keep_world_file: bool,
    /// Terrains' data folders that couldn't be loaded: saving keeps each as
    /// `<folder>.backup` before writing over it.
    damaged_terrains: Vec<String>,
    /// Each terrain's landscape (number and revision) as last loaded or
    /// saved, so saving writes only the ones that changed.
    saved_terrains: HashMap<InstanceId, (u64, u64)>,
}

impl EditorApp {
    /// An editor with `folder` open, or with nothing open if it's `None`.
    pub fn new(folder: Option<&Path>) -> Self {
        let world = World::new();
        let mut app = Self {
            explorer: Explorer::new(&world),
            world,
            project: None,
            assets: Assets::default(),
            generators: Default::default(),
            fracture_refresh: Default::default(),
            physics_drop: Default::default(),
            selected: None,
            selection: Vec::new(),
            plants: Default::default(),
            status_busy: None,
            recent_selections: (0, Vec::new()),
            lod_preview: None,
            version_history: Default::default(),
            input_settings: Default::default(),
            collision_groups: Default::default(),
            animator_inspector: Default::default(),
            main_window_pixels: None,
            pending_main_dock: None,
            pending_close_scene: false,
            pending_open_scene: false,
            window_icon: None,
            custom_material: None,
            group_mesh_dialog: None,
            palette: Default::default(),
            search: search::SearchIndex::new(),
            palette_was_open: false,
            find: Default::default(),
            references: None,
            maps_prompt: None,
            put_back_checked: None,
            history: History::new(),
            team: None,
            team_start: None,
            branding_previews: Default::default(),
            team_panel: Default::default(),
            repo: Default::default(),
            cloud: Default::default(),
            tool: Tool::default(),
            snap: Snap::default(),
            modes: Modes::default(),
            edit_pivot: false,
            build: BuildSettings::default(),
            pending_emits: Vec::new(),
            asking: None,
            upgrade_prompt: None,
            update_scripts_prompt: None,
            closing: false,
            output: Output::default(),
            console: Console::default(),
            pending_command: None,
            viewport: Box::new(Viewport::new()),
            ui_drag_baselines: HashMap::new(),
            shown_title: String::new(),
            last_active_at: None,
            frame_pace: None,
            next_present: None,
            display_pace: DisplayPace::default(),
            wake_log: wake_log::WakeLog::from_env(),
            dragged_parts: Vec::new(),
            last_drag: None,
            play: None,
            play_warm_up: None,
            play_settings: PlaySettings::default(),
            play_window: PlayWindow::default(),
            play_game_graphics: true,
            play_graphics: None,
            game_window: None,
            game_window_keys: None,
            drawing_game_window: false,
            headset_start: None,
            headset: None,
            headset_pads: Vec::new(),
            headset_took_renderer: false,
            watches: crate::watches::Watches::default(),
            pending_ui_activation: None,
            pending_ui_events: Vec::new(),
            nav_keys: Vec::new(),
            pending_game_input: Vec::new(),
            pad_nav: axcenity_ui::PadNavigation::default(),
            gamepads: None,
            focused_text: None,
            chat_typing: None,
            dev: dev_console::DevPlay::default(),
            pending_focus_lost: None,
            ui_warnings: Vec::new(),
            last_frame: None,
            pause_pressed: false,
            frame_paused: false,
            frame_step: false,
            profiler: Profiler::default(),
            last_drawn: None,
            mixer: crate::mixer::Mixer::default(),
            game_tests: crate::game_tests::GameTests::default(),
            plugins: crate::plugins::Plugins::default(),
            cook_textures: false,
            cooker: None,
            asset_check: AssetCheck::default(),
            advisor: Default::default(),
            tags: crate::tags::TagsPanel::default(),
            layers: Default::default(),
            layer_view: Default::default(),
            layer_sets: Default::default(),
            team_board: Default::default(),
            tabs: ScriptTabs::default(),
            luau: Default::default(),
            confirm_delete: None,
            confirm_attach: None,
            confirm_sky: None,
            levels_panel: Default::default(),
            plan_presets: Default::default(),
            new_looks: Default::default(),
            play_from_start: false,
            stale_light_probes: None,
            bake_probes_asked: false,
            bake_and_close: probe_bake::BakeAndClose::Off,
            probe_bake: None,
            build_job: None,
            build_window: files::BuildWindow::default(),
            export_model: export_model::ExportModelWindow::default(),
            underlays: Default::default(),
            browser_play: files::BrowserPlay::default(),
            constraint_tool: None,
            measure_tool: None,
            road_drag: None,
            route_preview: None,
            leg_shaping: Default::default(),
            point_nudge: None,
            road_edit: None,
            spline_segments: Vec::new(),
            pull_tool: None,
            shaping: None,
            tool_menus_wanted: HashMap::new(),
            properties_drawn: 0,
            fold_strip: egui::Rect::NOTHING,
            fold_last: None,
            face_tool: None,
            copy_run: None,
            guide_tool: None,
            road_tool: None,
            hedge_tool: None,
            stops_clear: None,
            last_path_kinds: [
                axcenity_procedural::PathPreset::Street,
                axcenity_procedural::PathPreset::Railway,
            ],
            place: place_browser::PlaceBrowser::default(),
            placing: None,
            utility_line: None,
            transit: transit_lines::TransitLines::default(),
            laying_road: None,
            laying_run: None,
            road_ghost_job: Default::default(),
            ground_job: None,
            ground_owed: road_ground::Owed::default(),
            lay_roads_in_tests: false,
            road_options: road_panel::RoadOptions::default(),
            picked_junction: None,
            copied_intersection: None,
            junction_cache: None,
            corner_drag: None,
            corner_handles: Vec::new(),
            road_preview: road_preview::RoadPreview::default(),
            road_kinds: road_kinds::RoadKinds::default(),
            road_kind: None,
            road_variant: None,
            road_kind_draft: None,
            road_kind_deleting: None,
            road_kind_update: None,
            road_draw: road_panel::RoadDrawSettings::default(),
            road_lines: road_panel::RoadLines::default(),
            lane_lines: lane_lines::LanePicker::default(),
            clearances: None,
            section: None,
            inside_cut: None,
            quantities: Default::default(),
            variant_recording: None,
            importing: None,
            import_queue: VecDeque::new(),
            converted: HashMap::new(),
            game_keys: GameKeys::default(),
            warnings: WarningCache::default(),
            appearance: Appearance::default(),
            settings: settings::SettingsWindow::default(),
            toasts: Toasts::default(),
            brand: None,
            loading: None,
            cover_until: None,
            cover_shown: false,
            cover_started: None,
            cover_uploads: 0,
            cover_settling: loading::Settling::default(),
            recent: Vec::new(),
            recent_tabs: welcome::RecentTabs::default(),
            openers: openers::Openers::default(),
            start: StartScreen::default(),
            thumbnail: None,
            tree_refresh: None,
            thumbnail_wanted: None,
            panorama: Default::default(),
            photo_match: Default::default(),
            viewport_rect: None,
            about_open: false,
            native_menu: Default::default(),
            learn_open: false,
            sound_preview: None,
            asset_browser: Box::default(),
            toolbox: ToolboxPanel::default(),
            inventory: Default::default(),
            depot_list: inventory::DepotList::default(),
            version_explorer: Default::default(),
            updates: Default::default(),
            toolbox_imports: HashMap::new(),
            animation: Box::default(),
            behavior: BehaviorTreeStudio::default(),
            dialogues: DialogueStudio::default(),
            data_tables: DataTableStudio::default(),
            materials: Default::default(),
            sequencer: Default::default(),
            model_studio: Default::default(),
            object_viewer: Default::default(),
            tree_studio: Default::default(),
            debris_studio: Default::default(),
            debris_environment: None,
            debris_inserts: HashMap::new(),
            effect_editor: Default::default(),
            character_studio: Default::default(),
            character_workspace: None,
            character_opening: None,
            characters_folder: None,
            edit_characters: Default::default(),
            block_tab_pointer: None,
            window_focus: None,
            world_step_origins: HashMap::new(),
            world_steps_seen: 0,
            undo_memory_mb: undo_budget::DEFAULT_UNDO_MB,
            undo_budget_said: false,
            scene_drawn_pass: None,
            ui_designer: Box::default(),
            terrain: TerrainStudio::default(),
            grade_view: terrain::GradeView::default(),
            river_view: terrain::RiverView::default(),
            mouth_view: terrain::MouthView::default(),
            coast_view: terrain::CoastView::default(),
            weather_ui: crate::weather_inspector::WeatherInspectorState::default(),
            surface_brush: crate::surface_brush::SurfaceBrush::default(),
            dropper: Default::default(),
            material_shelf: Default::default(),
            look_through: None,
            bookmark_state: Default::default(),
            environment_presets: Default::default(),
            scatter: Default::default(),
            layout: Layout::default(),
            saved_layouts: Default::default(),
            layout_name: None,
            pending_layout: None,
            simple_layout_answered: false,
            ribbon_tabs: RibbonTabs::default(),
            autorecover: Default::default(),
            blender_path: String::new(),
            steam_sdk: String::new(),
            templates_folder: None,
            template_draft: None,
            world_presets: Default::default(),
            light_cones: false,
            game_ui: false,
            view_cube: true,
            wind_dial: true,
            viewport_bar: true,
            scene_folds: String::new(),
            viewport_bar_state: Default::default(),
            ray_badge: true,
            ai: Default::default(),
            assistant: Default::default(),
            libraries: Default::default(),
            voices: Default::default(),
            move_guide: true,
            grid: true,
            grid_strength: DEFAULT_GRID_STRENGTH,
            colors: Default::default(),
            pending_window_move: None,
            overlays: OverlayToggles::default(),
            view_mode: ViewMode::Lit,
            nav_mesh: None,
            graphics: axcenity_render::GraphicsSettings::default(),
            capabilities: None,
            adapter: None,
            pipeline_cache: None,
            benchmark: Default::default(),
            movie: Default::default(),
            rebuilds: Rebuilds {
                source: EngineSource::for_rebuilds(),
                ..Rebuilds::default()
            },
            launching: None,
            pending_handoff: None,
        };
        if let Some(folder) = folder {
            app.open(folder);
        }
        app
    }

    /// Restores the settings saved by [`eframe::App::save`] (none in tests, or
    /// on the first run) and applies the look.
    /// When the settings file at `path` is there but gave nothing (eframe
    /// couldn't parse it: cut short by a crash or a full disk, or edited by
    /// hand), keeps a copy beside it and says the settings are back to their
    /// defaults, before the first save writes over it (QA-020). Every save
    /// writes the appearance, so a file read whole always has it.
    pub fn check_settings_file(&mut self, path: &Path, storage: Option<&dyn eframe::Storage>) {
        let read = storage.is_some_and(|storage| storage.get_string(APPEARANCE_KEY).is_some());
        let written = std::fs::metadata(path).is_ok_and(|file| file.len() > 0);
        if read || !written {
            return;
        }
        let backup = path.with_extension("ron.damaged");
        let kept = match std::fs::copy(path, &backup) {
            Ok(_) => format!("The damaged file is kept as `{}`.", backup.display()),
            Err(err) => format!("A copy of it couldn't be kept ({err})."),
        };
        self.output.warning(format!(
            "The editor's settings file `{}` couldn't be read, so recent projects, \
             appearance, layout and shortcuts are back to their defaults. {kept}",
            path.display()
        ));
        self.toasts
            .warning("Your editor settings couldn't be read and were reset.");
    }

    pub fn load_settings(&mut self, ctx: &egui::Context, storage: Option<&dyn eframe::Storage>) {
        // Tests never look at, or tidy, the real app data.
        if !cfg!(test) {
            self.update_results_on_start();
        }
        if let Some(storage) = storage {
            self.appearance = match storage.get_string(APPEARANCE_KEY) {
                Some(text) => Appearance::from_text(&text),
                None => Appearance {
                    theme: match storage.get_string(THEME_KEY).as_deref() {
                        Some("light") => theme::ThemeChoice::Light,
                        Some("system") => theme::ThemeChoice::System,
                        _ => theme::ThemeChoice::Dark,
                    },
                    ..Appearance::default()
                },
            };
            if let Some(text) = storage.get_string("shortcuts") {
                crate::shortcuts::load_overrides(&text);
            }
            // One folder per line. The project opened at startup stays first.
            let opened = std::mem::take(&mut self.recent);
            for line in storage.get_string(RECENT_KEY).unwrap_or_default().lines() {
                if let Some(link) = ProjectLink::read(Path::new(line)) {
                    self.recent.push(link);
                }
            }
            for link in opened.into_iter().rev() {
                start::remember(&mut self.recent, link);
            }
            self.recent.truncate(start::MAX_TRACKED);
            // New Project offers the folder the last project is in.
            if let Some(folder) = self.recent.first().and_then(|link| link.folder.parent()) {
                self.start.suggest_parent(folder.to_owned());
            }
            self.simple_layout_answered =
                storage.get_string(layouts::SIMPLE_LAYOUT_KEY).as_deref() == Some("answered");
            if let Some(text) = storage.get_string(LAYOUT_KEY) {
                self.layout = Layout::from_text(&text);
                self.offer_simple_layout();
            }
            self.saved_layouts = layouts::load_saved_layouts(storage);
            if let Some(text) = storage.get_string(RIBBON_TABS_KEY) {
                self.ribbon_tabs = RibbonTabs::from_text(&text);
            }
            if let Some(text) = storage.get_string(start::StartNav::KEY) {
                self.start.set_nav(start::StartNav::from_text(&text));
            }
            self.light_cones = storage.get_string(LIGHT_CONES_KEY).as_deref() == Some("on");
            if let Some(mb) = storage
                .get_string(undo_budget::UNDO_MEMORY_KEY)
                .and_then(|text| text.trim().parse::<u32>().ok())
            {
                self.undo_memory_mb = mb.clamp(64, 65536);
            }
            if let Some(text) = storage.get_string(autorecover::AUTORECOVER_KEY) {
                self.autorecover.read(&text);
            }
            if let Some(text) = storage.get_string(BLENDER_KEY) {
                self.blender_path = text;
            }
            if let Some(text) = storage.get_string(STEAM_SDK_KEY) {
                self.steam_sdk = text;
            }
            self.view_cube = storage.get_string(VIEW_CUBE_KEY).as_deref() != Some("off");
            if let Some(paper) = storage
                .get_string(SKETCH_PAPER_KEY)
                .and_then(|key| crate::viewport::paper::Paper::from_key(&key))
            {
                self.viewport.sketch_paper = paper;
            }
            if let Some(text) = storage.get_string(BOX_FILTER_KEY) {
                self.viewport.box_filter = crate::viewport::box_filter::BoxFilter::from_text(&text);
            }
            self.viewport.box_mode = storage.get_string(BOX_MODE_KEY).as_deref() == Some("on");
            self.wind_dial = storage.get_string(WIND_DIAL_KEY).as_deref() != Some("off");
            self.game_ui = storage.get_string(GAME_UI_KEY).as_deref() == Some("on");
            if let Some(text) = storage.get_string(PLAY_WINDOW_KEY) {
                self.play_window = PlayWindow::from_text(&text);
            }
            self.play_game_graphics =
                storage.get_string(PLAY_GRAPHICS_KEY).as_deref() != Some("editor");
            self.viewport_bar = storage.get_string(VIEWPORT_BAR_KEY).as_deref() != Some("off");
            self.scene_folds = storage
                .get_string(crate::scene_folds::STORAGE_KEY)
                .unwrap_or_default();
            crate::scene_folds::read_text(ctx, &self.scene_folds);
            self.ray_badge = storage.get_string(RAY_BADGE_KEY).as_deref() != Some("off");
            self.ai.allowed = storage.get_string(AI_CONNECTIONS_KEY).as_deref() == Some("on");
            if let Some(mode) = storage
                .get_string(AI_MOST_MODE_KEY)
                .and_then(|text| axcenity_mcp::Mode::from_name(&text))
            {
                self.ai.most_mode = mode;
            }
            self.ai.allow_imports = storage.get_string(AI_IMPORTS_KEY).as_deref() == Some("on");
            if let Some(text) = storage.get_string(ASSISTANT_MODELS_KEY) {
                self.assistant.connections =
                    axcenity_assistant::provider::connections_from_text(&text);
            }
            if let Some(text) = storage.get_string(ASSISTANT_ACTIVE_KEY) {
                self.assistant.active = text;
            }
            if let Some(mode) = storage
                .get_string(ASSISTANT_MODE_KEY)
                .and_then(|text| axcenity_mcp::Mode::from_name(&text))
            {
                self.assistant.mode = mode;
            }
            if let Some(text) = storage.get_string(team_panel::TEAM_CREATE_KEY) {
                self.team_panel.read_text(&text);
            }
            self.grid = storage.get_string(GRID_KEY).as_deref() != Some("off");
            self.move_guide = storage.get_string(MOVE_GUIDE_KEY).as_deref() != Some("off");
            axcenity_editor_kit::lengths::set(
                storage
                    .get_string(LENGTHS_KEY)
                    .and_then(|key| axcenity_core::units::LengthUnit::from_key(&key))
                    .unwrap_or_default(),
            );
            self.grid_strength = storage
                .get_string(GRID_STRENGTH_KEY)
                .and_then(|text| text.parse::<f32>().ok())
                .map_or(DEFAULT_GRID_STRENGTH, |strength| {
                    strength.clamp(MIN_GRID_STRENGTH, MAX_GRID_STRENGTH)
                });
            if let Some(text) = storage.get_string(COLOR_PALETTES_KEY) {
                self.colors = color_palette::Handle::new(color_palette::Library::from_text(&text));
            }
            self.overlays.colliders =
                storage.get_string(OVERLAY_COLLIDERS_KEY).as_deref() == Some("on");
            self.overlays.raycasts =
                storage.get_string(OVERLAY_RAYCASTS_KEY).as_deref() == Some("on");
            self.overlays.bounds = storage.get_string(OVERLAY_BOUNDS_KEY).as_deref() == Some("on");
            self.overlays.emitters =
                storage.get_string(OVERLAY_EMITTERS_KEY).as_deref() == Some("on");
            self.overlays.nav_mesh =
                storage.get_string(OVERLAY_NAV_MESH_KEY).as_deref() == Some("on");
            self.overlays.agent_paths =
                storage.get_string(OVERLAY_AGENT_PATHS_KEY).as_deref() == Some("on");
            self.overlays.constraints =
                storage.get_string(OVERLAY_CONSTRAINTS_KEY).as_deref() == Some("on");
            self.overlays.contacts =
                storage.get_string(OVERLAY_CONTACTS_KEY).as_deref() == Some("on");
            self.overlays.bodies = storage.get_string(OVERLAY_BODIES_KEY).as_deref() == Some("on");
            self.overlays.water = storage.get_string(OVERLAY_WATER_KEY).as_deref() == Some("on");
            self.overlays.streaming =
                storage.get_string(OVERLAY_STREAMING_KEY).as_deref() == Some("on");
            self.overlays.stream_editing =
                storage.get_string(STREAM_EDITING_KEY).as_deref() == Some("on");
            self.overlays.light_probes =
                storage.get_string(OVERLAY_LIGHT_PROBES_KEY).as_deref() == Some("on");
            self.overlays.skeletons =
                storage.get_string(OVERLAY_SKELETONS_KEY).as_deref() == Some("on");
            self.overlays.clearances =
                storage.get_string(OVERLAY_CLEARANCES_KEY).as_deref() == Some("on");
            if let Some(text) = storage.get_string(welcome::RecentTabs::KEY) {
                self.recent_tabs = welcome::RecentTabs::from_text(&text);
            }
            if let Some(text) = storage.get_string(openers::RecentEdits::KEY) {
                self.openers.recent = openers::RecentEdits::from_text(&text);
            }
            if let Some(text) = storage.get_string(CONSOLE_HISTORY_KEY) {
                self.console.load_history(&text);
            }
            if let Some(text) = storage.get_string(command_palette::RECENT_COMMANDS_KEY) {
                self.palette.load_recent(&text);
            }
            if let Some(text) = storage.get_string(updates::UPDATES_KEY) {
                self.updates.prefs = updates::Updates::load(&text);
            }
            if let Some(settings) = storage
                .get_string(GRAPHICS_KEY)
                .and_then(|text| serde_json::from_str(&text).ok())
            {
                self.graphics = settings;
            }
            self.benchmark.report = storage
                .get_string(crate::graphics_benchmark::REPORT_KEY)
                .and_then(|text| crate::graphics_benchmark::GraphicsBenchmark::load(&text));
            self.rebuilds.on_change =
                storage.get_string(engine::REBUILD_KEY).as_deref() == Some("on");
            self.rebuilds.relaunch_automatically =
                storage.get_string(engine::RELAUNCH_KEY).as_deref() == Some("on");
            self.rebuilds.expected = storage
                .get_string(engine::BUILD_UNITS_KEY)
                .and_then(|text| text.parse().ok())
                .unwrap_or(0);
        }
        theme::apply(ctx, &self.appearance);
    }
}

fn quoted_list(items: &[&str]) -> String {
    let quoted: Vec<String> = items.iter().map(|item| format!("`{item}`")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The world the panels and viewport show: the game's during Play, otherwise
/// the one being edited.
///
/// This takes the two fields instead of `&self`, so the result only borrows
/// those two, and other fields (the Explorer, the viewport) can still be
/// changed while it's in use. `'a` says the returned world lives as long as
/// the borrowed fields.
fn shown<'a>(world: &'a World, play: &'a Option<Play>) -> &'a World {
    play.as_ref().map_or(world, |play| play.world())
}

impl eframe::App for EditorApp {
    /// Takes the keys that move the game UI's focus during Play before
    /// egui sees them, so Tab and the arrows don't move egui's own focus.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        if let Some(log) = &mut self.wake_log {
            log.before_frame(ctx, raw_input);
        }
        // First, so keys chosen from the macOS menu bar reach Play's too.
        self.take_native_menu_input(raw_input);
        self.take_nav_keys(ctx, raw_input);
    }

    /// Called by eframe before each frame it draws, and in place of one
    /// while the window is hidden (covered, minimized, the screen
    /// locked), when no UI pass runs at all. A game played in a VR
    /// headset plays on then: its wearer isn't looking at this window.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let hidden = ctx.input(|input| input.viewport().visible() == Some(false));
        if hidden && (self.headset.is_some() || self.headset_start.is_some()) {
            self.headset_frames_unseen(ctx);
        }
    }

    /// Called by eframe to draw each frame (only when something changed,
    /// such as mouse movement, unless a frame is requested). `ui` covers
    /// the whole window.
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let frame_started = Instant::now();
        self.run_native_menu_clicks(&ctx);
        self.frame(ui, frame.wgpu_render_state());
        // Kept for `save`, which has no Context.
        let folds = crate::scene_folds::to_text(&ctx);
        if folds != self.scene_folds {
            self.scene_folds = folds;
        }
        // After the frame, so the menu bar shows what it changed.
        self.sync_native_menu(&ctx);
        let cpu = frame_started.elapsed();
        self.viewport_bar_state.note_editor_frame(cpu);
        self.pace_display(&ctx, frame, frame_started, cpu);
        self.pace_frame();
        // Restart now, on the viewport's ray tracing badge.
        if self.viewport.take_restart_request() {
            self.restart_editor();
        }
        // Relaunching into a rebuilt editor, or restarting, saves the
        // settings first.
        self.launch(&ctx, frame);
        // Tests call `frame` without a window, so the window's resize edges
        // live here.
        window_frame::edges(&ctx);
    }

    /// Saves the look, the layout and the recent projects. eframe calls
    /// this now and then, and when the window closes.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        // History lines still folding go to the project's files.
        self.flush_history();
        storage.set_string(APPEARANCE_KEY, self.appearance.to_text());
        storage.set_string("shortcuts", crate::shortcuts::save_overrides());
        storage.set_string(updates::UPDATES_KEY, self.updates.to_text());
        let recent: Vec<String> = self
            .recent
            .iter()
            .map(|link| link.folder.display().to_string())
            .collect();
        storage.set_string(LAYOUT_KEY, self.layout.to_text());
        storage.set_string(layouts::SAVED_LAYOUTS_KEY, self.saved_layouts.to_text());
        if self.simple_layout_answered {
            storage.set_string(layouts::SIMPLE_LAYOUT_KEY, "answered".to_owned());
        }
        storage.set_string(RIBBON_TABS_KEY, self.ribbon_tabs.to_text());
        storage.set_string(start::StartNav::KEY, self.start.nav().to_text());
        let cones = if self.light_cones { "on" } else { "off" };
        storage.set_string(LIGHT_CONES_KEY, cones.to_owned());
        let game_ui = if self.game_ui { "on" } else { "off" };
        storage.set_string(GAME_UI_KEY, game_ui.to_owned());
        storage.set_string(autorecover::AUTORECOVER_KEY, self.autorecover.to_text());
        storage.set_string(
            undo_budget::UNDO_MEMORY_KEY,
            self.undo_memory_mb.to_string(),
        );
        storage.set_string(BLENDER_KEY, self.blender_path.clone());
        storage.set_string(STEAM_SDK_KEY, self.steam_sdk.clone());
        let cube = if self.view_cube { "on" } else { "off" };
        storage.set_string(VIEW_CUBE_KEY, cube.to_owned());
        storage.set_string(SKETCH_PAPER_KEY, self.viewport.sketch_paper.key());
        storage.set_string(BOX_FILTER_KEY, self.viewport.box_filter.to_text());
        let box_mode = if self.viewport.box_mode { "on" } else { "off" };
        storage.set_string(BOX_MODE_KEY, box_mode.to_owned());
        let dial = if self.wind_dial { "on" } else { "off" };
        storage.set_string(WIND_DIAL_KEY, dial.to_owned());
        storage.set_string(PLAY_WINDOW_KEY, self.play_window.to_text().to_owned());
        let play_graphics = if self.play_game_graphics {
            "game"
        } else {
            "editor"
        };
        storage.set_string(PLAY_GRAPHICS_KEY, play_graphics.to_owned());
        let bar = if self.viewport_bar { "on" } else { "off" };
        storage.set_string(VIEWPORT_BAR_KEY, bar.to_owned());
        storage.set_string(crate::scene_folds::STORAGE_KEY, self.scene_folds.clone());
        let badge = if self.ray_badge { "on" } else { "off" };
        storage.set_string(RAY_BADGE_KEY, badge.to_owned());
        let ai = if self.ai.allowed { "on" } else { "off" };
        storage.set_string(AI_CONNECTIONS_KEY, ai.to_owned());
        storage.set_string(AI_MOST_MODE_KEY, self.ai.most_mode.name().to_owned());
        let imports = if self.ai.allow_imports { "on" } else { "off" };
        storage.set_string(AI_IMPORTS_KEY, imports.to_owned());
        storage.set_string(
            ASSISTANT_MODELS_KEY,
            axcenity_assistant::provider::connections_to_text(&self.assistant.connections),
        );
        storage.set_string(ASSISTANT_ACTIVE_KEY, self.assistant.active.clone());
        storage.set_string(ASSISTANT_MODE_KEY, self.assistant.mode.name().to_owned());
        storage.set_string(team_panel::TEAM_CREATE_KEY, self.team_panel.to_text());
        let grid = if self.grid { "on" } else { "off" };
        storage.set_string(GRID_KEY, grid.to_owned());
        let guide = if self.move_guide { "on" } else { "off" };
        storage.set_string(MOVE_GUIDE_KEY, guide.to_owned());
        storage.set_string(
            LENGTHS_KEY,
            axcenity_editor_kit::lengths::shown().key().to_owned(),
        );
        storage.set_string(GRID_STRENGTH_KEY, self.grid_strength.to_string());
        storage.set_string(COLOR_PALETTES_KEY, self.colors.get().to_text());
        let flag = |on| if on { "on" } else { "off" };
        storage.set_string(
            OVERLAY_COLLIDERS_KEY,
            flag(self.overlays.colliders).to_owned(),
        );
        storage.set_string(
            OVERLAY_RAYCASTS_KEY,
            flag(self.overlays.raycasts).to_owned(),
        );
        storage.set_string(OVERLAY_BOUNDS_KEY, flag(self.overlays.bounds).to_owned());
        storage.set_string(
            OVERLAY_EMITTERS_KEY,
            flag(self.overlays.emitters).to_owned(),
        );
        storage.set_string(
            OVERLAY_NAV_MESH_KEY,
            flag(self.overlays.nav_mesh).to_owned(),
        );
        storage.set_string(
            OVERLAY_AGENT_PATHS_KEY,
            flag(self.overlays.agent_paths).to_owned(),
        );
        storage.set_string(
            OVERLAY_CONSTRAINTS_KEY,
            flag(self.overlays.constraints).to_owned(),
        );
        storage.set_string(
            OVERLAY_CONTACTS_KEY,
            flag(self.overlays.contacts).to_owned(),
        );
        storage.set_string(OVERLAY_BODIES_KEY, flag(self.overlays.bodies).to_owned());
        storage.set_string(OVERLAY_WATER_KEY, flag(self.overlays.water).to_owned());
        storage.set_string(
            OVERLAY_STREAMING_KEY,
            flag(self.overlays.streaming).to_owned(),
        );
        storage.set_string(
            STREAM_EDITING_KEY,
            flag(self.overlays.stream_editing).to_owned(),
        );
        storage.set_string(
            OVERLAY_LIGHT_PROBES_KEY,
            flag(self.overlays.light_probes).to_owned(),
        );
        storage.set_string(
            OVERLAY_SKELETONS_KEY,
            flag(self.overlays.skeletons).to_owned(),
        );
        storage.set_string(
            OVERLAY_CLEARANCES_KEY,
            flag(self.overlays.clearances).to_owned(),
        );
        storage.set_string(CONSOLE_HISTORY_KEY, self.console.history_text());
        storage.set_string(welcome::RecentTabs::KEY, self.recent_tabs.to_text());
        storage.set_string(openers::RecentEdits::KEY, self.openers.recent.to_text());
        storage.set_string(
            command_palette::RECENT_COMMANDS_KEY,
            self.palette.recent_text(),
        );
        if let Ok(text) = serde_json::to_string(&self.graphics) {
            storage.set_string(GRAPHICS_KEY, text);
        }
        settings::remember_ray_tracing(self.graphics.ray_tracing());
        if let Some(text) = self.benchmark.saved() {
            storage.set_string(crate::graphics_benchmark::REPORT_KEY, text);
        }
        storage.set_string(
            engine::REBUILD_KEY,
            flag(self.rebuilds.on_change).to_owned(),
        );
        storage.set_string(
            engine::RELAUNCH_KEY,
            flag(self.rebuilds.relaunch_automatically).to_owned(),
        );
        storage.set_string(engine::BUILD_UNITS_KEY, self.rebuilds.expected.to_string());
        storage.set_string(RECENT_KEY, recent.join("\n"));
        // An empty value doesn't parse, so the next start uses the default size.
        storage.set_string(WINDOW_KEY, String::new());
    }
}

/// What [`EditorApp::pace_display`] keeps between frames.
pub(crate) struct DisplayPace {
    pacer: axcenity_render::FramePacer,
    /// When the last frame started.
    last_started: Option<Instant>,
    /// How often the window's display refreshes, as last asked.
    refresh: Option<Duration>,
    frames: u64,
    /// `AXCENITY_FRAME_CALLBACKS=on`: every frame waits for the display,
    /// as upstream egui has it.
    always_waits: bool,
}

impl DisplayPace {
    /// The display is asked its rate every this many frames.
    const ASK_EVERY: u64 = 120;
    /// Asking whether a finished frame is finished takes microseconds:
    /// less than this wasn't waiting for the GPU.
    const WAITED: Duration = Duration::from_micros(300);

    pub(crate) fn new(always_waits: bool) -> Self {
        Self {
            pacer: axcenity_render::FramePacer::default(),
            last_started: None,
            refresh: None,
            frames: 0,
            always_waits,
        }
    }
}

impl Default for DisplayPace {
    fn default() -> Self {
        Self::new(frames_always_wait_for_the_display(
            std::env::var("AXCENITY_FRAME_CALLBACKS").ok().as_deref(),
        ))
    }
}

/// Whether every frame waits for the display to show the last one before
/// it starts, as upstream egui has it, whatever the frames cost: only
/// when `AXCENITY_FRAME_CALLBACKS` says `on` or `1`. There to compare the
/// two, and as a way back should a compositor misbehave.
pub(crate) fn frames_always_wait_for_the_display(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("on" | "1")
    )
}

/// The refresh the editor's frames are compared with: the display's, or
/// the steady frame rate's grid while frames are held to it and it's the
/// slower of the two (a frame held to 60 Hz on a 240 Hz display hasn't
/// missed anything).
fn paced_refresh(display: Option<Duration>, steady_hz: u32, steady: bool) -> Option<Duration> {
    let grid =
        (steady && steady_hz > 0).then(|| Duration::from_secs_f64(1.0 / f64::from(steady_hz)));
    match (display, grid) {
        (Some(display), Some(grid)) => Some(display.max(grid)),
        (display, grid) => display.or(grid),
    }
}

/// How far apart steady frames are held, if at all: only when someone
/// chose a frame rate limit (`limit_hz`, 0 for none, the default). Timing
/// the editor (`AXCENITY_FRAME_LOG`) times the scene, never the grid.
fn held_apart(steady: bool, limit_hz: u32) -> Option<Duration> {
    (steady && limit_hz > 0 && !viewport_bar::frame_log_on())
        .then(|| Duration::from_secs_f64(1.0 / f64::from(limit_hz)))
}

/// When to present the frame built at `now`, and when the one after it is
/// due, on a grid `interval` apart that `scheduled` is the next point of.
/// A frame that's late by less than an interval goes out at once and the
/// grid holds; later than that, the grid restarts from now.
fn next_present(
    now: Instant,
    scheduled: Option<Instant>,
    interval: std::time::Duration,
) -> (Instant, Instant) {
    let due = match scheduled {
        Some(at) if at >= now => at,
        Some(at) if now.duration_since(at) < interval => at,
        _ => now,
    };
    (due, due + interval)
}

/// Sleeps until `when`: the OS sleep for all but the last bit (it can
/// overshoot by a millisecond or two), then spins for the rest.
fn wait_until(when: Instant) {
    const SPIN: std::time::Duration = std::time::Duration::from_millis(2);
    let now = Instant::now();
    if when > now + SPIN {
        std::thread::sleep(when - now - SPIN);
    }
    while Instant::now() < when {
        std::hint::spin_loop();
    }
}

impl EditorApp {
    /// egui only draws when input comes, so small mouse movements give
    /// bursts of frames with gaps between them. On a variable refresh rate
    /// (FreeSync, G-Sync) display the refresh rate then swings with them,
    /// and many panels (OLED and VA especially) brighten and dim as it
    /// does: a flicker. Windows puts windowed apps on VRR too. So after any
    /// input, keep drawing for [`STEADY_FRAME_SECONDS`]: the rate holds
    /// steady while someone works, and an idle editor still draws nothing.
    ///
    /// A frame nobody here asked for after a gap (a file changed, a
    /// background job finished) is the same lone frame, so it counts as
    /// input. With Hold the refresh rate steady on, a focused window never
    /// goes idle at all, for panels that react to the rate dropping too.
    fn keep_frames_steady(&mut self, ctx: &egui::Context) {
        let (now, input, focused) = ctx.input(|input| {
            let active =
                !input.events.is_empty() || input.pointer.any_down() || !input.keys_down.is_empty();
            (input.time, active, input.viewport().focused == Some(true))
        });
        let woke = self
            .frame_pace
            .is_some_and(|(at, asked)| !asked && now - at > WAKE_GAP_SECONDS);
        if input || woke {
            self.last_active_at = Some(now);
        }
        // The start screen's backdrop moves all the time, so while it shows
        // (and the window has focus) frames keep coming on the steady grid
        // rather than on a timer of its own. Reduce motion stills it.
        let start_moving = self.project.is_none() && !self.appearance.reduce_motion;
        let steady = self
            .last_active_at
            .is_some_and(|at| now - at < STEADY_FRAME_SECONDS)
            || ((self.appearance.hold_refresh || start_moving) && focused)
            // Timing the editor: frames come whether or not anything changed.
            || viewport_bar::frame_log_on();
        self.frame_pace = Some((now, steady));
        if steady {
            ctx.request_repaint();
        }
    }

    /// Decides whether the next frame waits for the display to show this
    /// one before it starts, which is how egui paces a window under
    /// Wayland, or starts at once, while the GPU still draws this one
    /// (`axcenity_render::FramePacer`). Waiting is right for a light
    /// scene and costs a heavy one more than half its frame rate: Desert
    /// Homestead with ray tracing was shown at 27 frames a second waiting
    /// and 39 not, in a debug build (`docs/rendering/performance.md`,
    /// "The CPU and the GPU took turns"). `started` and `cpu` are this
    /// frame's start and its work on the CPU.
    fn pace_display(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
        started: Instant,
        cpu: Duration,
    ) {
        // Play in a Window draws the game's window inside this frame, so
        // while it has the focus this window's frames are the game's and
        // are paced as a focused window's. Paced as an unfocused (maybe
        // hidden) one, the CPU and GPU took turns: 18 frames a second
        // where the Scene View drew 46 (Overgrown Street, 2026-12-05).
        let game_focused = self.game_window_shown()
            && self
                .game_window_keys
                .as_ref()
                .is_some_and(|keys| keys.focused);
        let pace = &mut self.display_pace;
        let interval = pace
            .last_started
            .replace(started)
            .map(|last| started.saturating_duration_since(last));
        let gpu_wait = self.viewport_bar_state.take_gpu_wait();
        // The display's rate, asked for now and then: the window can move.
        if pace.frames.is_multiple_of(DisplayPace::ASK_EVERY) {
            pace.refresh = frame
                .winit_window()
                .and_then(|window| window.current_monitor())
                .and_then(|monitor| monitor.refresh_rate_millihertz())
                .filter(|millihertz| *millihertz > 0)
                .map(|millihertz| Duration::from_secs_f64(1000.0 / f64::from(millihertz)));
        }
        pace.frames += 1;
        // Only a frame the last one asked for says how fast frames come:
        // one drawn after a rest, or on a timer, came when it was wanted.
        if let Some(interval) = interval
            && ctx.requested_repaint_last_pass()
        {
            let steady = self.frame_pace.is_some_and(|(_, steady)| steady);
            pace.pacer.set_refresh(paced_refresh(
                pace.refresh,
                self.appearance.steady_hz,
                steady,
            ));
            pace.pacer.frame(axcenity_render::PacedFrame {
                interval,
                cpu: cpu.saturating_sub(gpu_wait),
                waited_for_gpu: gpu_wait >= DisplayPace::WAITED,
            });
        }
        // A window without focus waits whatever its frames cost: it may
        // be hidden, which under Wayland nothing else says
        // (`FramePacer::waits_for_display_when`).
        let focused = game_focused || ctx.input(|input| input.viewport().focused != Some(false));
        // A game in a VR headset is paced by the headset: its frames
        // never wait for this window's display (`headset_play.rs`).
        let in_headset = self.headset.is_some();
        eframe::egui_wgpu::winit::set_pre_present_notify(
            !in_headset && (pace.always_waits || pace.pacer.waits_for_display_when(focused)),
        );
    }

    /// Steady frames come as fast as each is ready, so their lengths still
    /// vary with the work in them, and a variable refresh rate display
    /// follows every one. Someone whose display flickers for it can choose
    /// a frame rate limit (`Appearance::steady_hz`, off by default): while
    /// frames are steady, each is then held until the next point on that
    /// fixed grid before it's presented, which the display sees as one
    /// rate. A frame that misses its point takes the next one, so the grid
    /// holds. Runs after the frame is built, just before eframe presents
    /// it.
    fn pace_frame(&mut self) {
        let steady = self.frame_pace.is_some_and(|(_, steady)| steady);
        let Some(interval) = held_apart(steady, self.appearance.steady_hz) else {
            self.next_present = None;
            self.viewport_bar_state.note_pace(viewport_bar::Pace::Free);
            return;
        };
        let now = Instant::now();
        let (due, next) = next_present(now, self.next_present, interval);
        self.next_present = Some(next);
        // Ready early enough to be made to wait: the grid sets the rate.
        let held = due.saturating_duration_since(now) > HELD_AT_LEAST;
        self.viewport_bar_state.note_pace(if held {
            viewport_bar::Pace::Held(self.appearance.steady_hz)
        } else {
            viewport_bar::Pace::Free
        });
        wait_until(due);
    }

    /// What a frame of the game's viewport did to its UI during Play: a
    /// button clicked, the mouse for the game's input, what was scrolled
    /// and which widgets changed, the text box clicked, and the layout's
    /// warnings (each said once).
    fn take_game_ui(&mut self, output: &mut ViewportOutput) {
        if output.activated.is_some() {
            self.pending_ui_activation = output.activated;
        }
        if self.playing() {
            self.pending_game_input
                .extend(std::mem::take(&mut output.game_input));
        }
        if let Some(play) = self.play.as_mut() {
            for (id, at) in std::mem::take(&mut output.scrolled) {
                let _ = play.world_mut().set_property(
                    id,
                    "CanvasPosition",
                    axcenity_core::Value::Vector2(at),
                );
            }
            // Setting a widget's Value fires its ValueChanged in the game.
            for (id, value) in std::mem::take(&mut output.widget_values) {
                let _ = play.world_mut().set_property(id, "Value", value);
            }
        }
        if self.playing() {
            self.pending_ui_events
                .extend(std::mem::take(&mut output.ui_events));
        }
        if self.playing() {
            if output.text_box.is_some() {
                self.focused_text = output.text_box;
            } else if output.viewport_clicked
                && let Some(id) = self.focused_text.take()
            {
                self.pending_focus_lost = Some(id);
            }
        }
        let fresh: Vec<String> = output
            .ui_warnings
            .iter()
            .filter(|warning| !self.ui_warnings.contains(warning))
            .cloned()
            .collect();
        self.ui_warnings.clone_from(&output.ui_warnings);
        for warning in fresh {
            self.output.warning(warning);
        }
    }

    /// One frame: game time during Play, then the menu bar, the ribbon and
    /// the dock (or the start screen), then windows and overlays. Separate
    /// from `update` so tests can draw it without a window.
    /// One frame of the editor, drawn into `ui`, which covers the window.
    pub(crate) fn frame(&mut self, ui: &mut egui::Ui, render_state: Option<&RenderState>) {
        // `Context` is a cheap shared handle; this copy leaves `ui` free to
        // lay out the panels below.
        let ctx = &ui.ctx().clone();
        color_palette::install(ctx, &self.colors);
        style_pictures::keep_gpu(ctx, render_state);
        // First, so whatever this frame's clicks and keys do sees the
        // ground a let go road left put back.
        self.ground_frame(ctx);
        self.plants_frame();
        // Fill the low ground's preview goes once the Water step isn't shown.
        self.settle_fill_preview();
        // The Assets panel draws its 3D tiles' pictures and live views on it.
        if self.asset_browser.render_state.is_none() {
            self.asset_browser.render_state = render_state.cloned();
        }
        // The window's close button: stop it and ask first if there are
        // unsaved changes. `closing` lets the close through once allowed.
        if ctx.input(|input| input.viewport().close_requested()) {
            if !self.closing && self.unsaved() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.asking = Some(Discard::Quit);
            } else {
                // Saved, or the changes were let go: a last upload to the
                // project's repository, then a hosted session ends with
                // nothing to recover, and so does AutoRecover.
                self.autorecover_done();
                self.repo_close();
                self.end_team_for_quit();
            }
        }
        self.keep_frames_steady(ctx);
        if self.brand.is_none() {
            self.brand = Some(Brand::load(ctx));
        }
        if self.capabilities.is_none()
            && let Some(render_state) = render_state
        {
            let info = render_state.adapter.get_info();
            self.capabilities = Some(axcenity_render::read_capabilities(
                &render_state.device,
                Some(&info),
            ));
            self.adapter = Some(format!(
                "{} ({:?}, {:?}, driver {} {})",
                info.name, info.backend, info.device_type, info.driver, info.driver_info
            ));
            self.profiler
                .set_gpu(axcenity_render::gpu_report(&render_state.adapter));
            self.pipeline_cache = axcenity_render::pipeline_cache::DiskPipelineCache::open(
                &render_state.device,
                &info,
            );
        }
        // Engine code changed: rebuild in the background (debug editors only).
        self.engine_frame(ctx);
        // While a project loads, only the header and the loading screen;
        // meanwhile the viewport's renderer is made, ready for it.
        if self.loading.is_some()
            && let Some(render_state) = render_state
        {
            self.viewport
                .make_renderer_in_background(render_state, &self.graphics);
        }
        if self.follow_loading(ctx) {
            self.loading_frame(ui);
            return;
        }
        // A texture dropped on or set on something is read on other threads,
        // so the window keeps going while a 4K set decodes (the bottom-right
        // note says how far it is). Each opened project's assets start
        // reading on the frame they arrive.
        if !self.assets.loads_textures_in_background() {
            let ctx = ctx.clone();
            self.assets
                .load_textures_in_background(move || ctx.request_repaint());
        }
        // Files changed by other programs, such as a script saved in VS Code.
        if let Some(project) = &self.project {
            project.watcher.wake(ctx);
        }
        self.check_disk();
        // AI clients' calls (Settings > AI connections), before this frame's
        // input, so what they change is drawn now.
        self.ai_frame(ctx);
        // The Assistant panel's chat: its answers and tool calls.
        self.assistant_frame(ctx);
        let seconds = ctx
            .input(|input| f64::from(input.stable_dt))
            .min(MAX_FRAME_SECONDS);
        self.plugins_frame(seconds);
        self.plugin_shortcuts(ctx);
        self.bake_and_close_frame(ctx);
        if self.bake_probes_asked {
            self.bake_probes_asked = false;
            self.start_probe_bake();
        }
        if self.probe_bake.is_some()
            && let Some(render_state) = render_state
        {
            self.step_probe_bake(
                &render_state.device,
                &render_state.queue,
                probe_bake::FRAME_BUDGET,
            );
        }
        self.finish_thumbnail(ctx);
        self.follow_tree_refresh();
        self.finish_panorama(ctx);
        // Taken from the input before the viewport sees it, so the S doesn't
        // also fly the camera backward.
        // Character Studio has its own Ctrl+S (and Ctrl+Z): over it, the
        // Game Editor's keys are left to it, so a game's world isn't saved
        // or undone out of sight (refinement R10).
        let studio = self.character_workspace.is_some();
        if !studio && ctx.input_mut(|input| shortcuts::consume(input, shortcuts::Action::Save)) {
            self.save();
        }
        if ctx.input_mut(|input| shortcuts::consume(input, shortcuts::Action::Settings)) {
            self.settings.open = !self.settings.open;
        }
        self.terrain_frame(ctx);
        self.scatter_frame(ctx);
        self.surface_brush_frame(ctx);
        // Collaborate: send what this frame's tools did, then catch up.
        self.team_frame();
        // The project's repository: automatic checkpoints and uploads.
        self.repo_frame();
        if let Some(every) = self.team_wants_frames() {
            ctx.request_repaint_after(every);
        }
        self.generate_frame();
        // Single trees of lines selected are looked for in what was made.
        self.keep_standing_pieces();
        // Draw again when a traffic signal's lamp changes.
        if self.play.is_none()
            && let Some(wait) = self
                .generators
                .next_signal_change(&self.world, axcenity_procedural::signal_clock())
        {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.02)));
        }
        self.refresh_fractures();
        // Before the editor's keys: a drop takes Enter and Escape.
        self.physics_drop_frame(ctx);
        self.palette_frame(ctx);
        self.css_shortcut(ctx);
        // The main window has the keyboard, so its tab in use is undo's.
        if ctx.input(|input| input.viewport().focused != Some(false)) {
            self.window_focus = None;
        }
        self.note_world_steps();
        self.keep_undo_in_budget();
        if !studio {
            self.shortcuts(ctx);
        }
        // Described characters show their description in edit mode
        // (OPEN-21).
        self.edit_characters_frame();
        // Set again if the Model Studio is drawn under the mouse this frame;
        // a closed or hidden tab mustn't keep the keys.
        self.model_studio.forget_pointer();
        self.block_tab_pointer = None;

        // During Play, run a game frame before anything is drawn, so every
        // panel shows the world as it is now. Then ask for the next frame
        // straight away: games keep moving without input. Paused at a
        // breakpoint, the game holds still and waits for Continue.
        self.sync_breakpoints();
        if self.play.is_none() {
            // Outside Play the console starts over.
            self.type_dev_console(&[], false);
        }
        // The game window's keys from its last frame (dropped while paused,
        // as the editor window's are).
        let window_keys = self.game_window_keys.take();
        // Play in a VR headset: it starts once the headset has answered,
        // and then the headset's frames pace the game's. This waits for
        // its next one.
        self.headset_poll(ctx, render_state);
        let headset = self.headset_begin();
        if self.playing() && !self.paused() {
            let now = Instant::now();
            let seconds = self
                .last_frame
                .map_or(0.0, |last| (now - last).as_secs_f64())
                .min(MAX_FRAME_SECONDS);
            self.last_frame = Some(now);
            // Keys go to LocalScripts, unless a text box is being typed in.
            // (Read inside `input`, then used outside it: see the deadlock
            // trap in the crate's CLAUDE.md.)
            // With the game in its own window, the keys are that window's.
            let (events, modifiers, focused, widget_keyboard) =
                match window_keys.filter(|_| self.game_window_shown()) {
                    Some(keys) => (
                        keys.events,
                        keys.modifiers,
                        keys.focused,
                        keys.widget_has_keyboard,
                    ),
                    None => {
                        let (events, modifiers, focused) = ctx
                            .input(|input| (input.events.clone(), input.modifiers, input.focused));
                        (events, modifiers, focused, ctx.egui_wants_keyboard_input())
                    }
                };
            // F9 opens the Game Console, which then has the keys.
            let console = self.type_dev_console(&events, widget_keyboard);
            self.type_chat(&events, widget_keyboard || console);
            let typing = self.focused_text.is_some()
                || self.chat_typing.is_some()
                || console
                || widget_keyboard;
            if let Some(id) = self.focused_text
                && let Some(session) = &mut self.play
            {
                for event in &events {
                    let command = match event {
                        egui::Event::Text(text) => {
                            Some(axcenity_ui::TextCommand::Insert(text.clone()))
                        }
                        egui::Event::Key {
                            key: egui::Key::Backspace,
                            pressed: true,
                            ..
                        } => Some(axcenity_ui::TextCommand::Backspace),
                        egui::Event::Key {
                            key: egui::Key::Enter,
                            pressed: true,
                            ..
                        } => Some(axcenity_ui::TextCommand::Submit),
                        _ => None,
                    };
                    if matches!(
                        event,
                        egui::Event::Key {
                            key: egui::Key::Escape,
                            pressed: true,
                            ..
                        }
                    ) {
                        self.focused_text = None;
                        self.pending_focus_lost = Some(id);
                        break;
                    }
                    let Some(command) = command else {
                        continue;
                    };
                    match session.edit_text(id, command, &mut self.output) {
                        Ok(axcenity_ui::TextOutcome::Finished) => {
                            self.focused_text = None;
                            self.pending_focus_lost = Some(id);
                            break;
                        }
                        Ok(_) => {}
                        Err(crash) => {
                            self.crashed(crash);
                            break;
                        }
                    }
                }
            }
            // Focus moves before the game's input, as in the player.
            self.navigate_play_ui(seconds as f32);
            let keys = self.game_keys.read(&events, modifiers, focused, typing);
            let mut input = std::mem::take(&mut self.pending_game_input);
            input.extend(keys.into_iter().map(axcenity_core::input::InputEvent::from));
            let activation = self.pending_ui_activation.take();
            let focus_lost = self.pending_focus_lost.take();
            // `timescale` in the console speeds the game up or slows it.
            self.note_dev_frame(seconds);
            let seconds = seconds * self.dev.time_scale;
            self.play_frame(seconds, &input, activation, focus_lost);
            if headset != headset_play::HeadsetPass::Out {
                // Into the headset, and more of its frames before this
                // window is drawn again: they don't wait for the monitor.
                self.headset_draw(ctx, seconds as f32, true);
                if headset == headset_play::HeadsetPass::Frame {
                    self.headset_more_frames(ctx, now);
                }
            }
            ctx.request_repaint();
        } else if headset != headset_play::HeadsetPass::Out {
            // Paused at a breakpoint: the game holds still, and its
            // wearer still looks around in it. (What their controllers do
            // meanwhile waits for Continue: a stick let go must be heard.)
            self.headset_draw(ctx, 0.0, false);
            ctx.request_repaint();
        }
        // In a headset the cursor is the editor's: a hand points there.
        let mouse = self
            .play
            .as_ref()
            .filter(|_| !self.in_headset())
            .map_or((axcenity_core::MouseBehavior::Default, true), |play| {
                play.mouse()
            });
        // In the window the game shows in.
        let cursor_window = self
            .game_window
            .as_ref()
            .filter(|_| self.game_window_shown())
            .map_or(egui::ViewportId::ROOT, GameWindow::viewport_id);
        self.viewport.hold_cursor(ctx, mouse, cursor_window);
        // The LOD Inspector's preview lasts while it's open on the part.
        if let Some((id, _)) = self.lod_preview
            && (self.selected != Some(id) || !self.layout.is_open(Pane::LodInspector))
        {
            self.lod_preview = None;
        }
        self.viewport.lod_preview = self
            .lod_preview
            .map(|(id, level)| (axcenity_scene::item_id(id), level));
        // However Play ended (Stop, a crash, another project), the
        // Profiler's readings freeze.
        if !self.playing() {
            self.profiler.stop();
            self.mixer.stop();
        }

        let title = self.title();
        if title != self.shown_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.shown_title = title;
        }

        // With no project open, the start screen takes the place of the
        // toolbar, the Explorer, the tabs and the viewport; Character
        // Studio does too while it's open, over a project as well (the
        // round trip, refinement R10).
        let has_project = self.project.is_some() && !studio;

        // Panels take their space in the order they're added: the menu bar
        // spans the whole top, then the Explorer (with Properties under it)
        // runs down the whole right side, then the Output fits under the viewport.
        self.update_warnings();
        self.note_recent_selection();
        let now = ctx.input(|input| input.time);
        if self.check_scripts(now) {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
        let palette = theme::palette(ctx);
        // The header is the window's only title bar (see `window_frame.rs`).
        egui::Panel::top("menu bar")
            .exact_size(window_frame::HEIGHT)
            .frame(egui::Frame::new().fill(palette.app_bg))
            .show(ui, |ui| self.title_bar(ui));
        if has_project {
            // The toolbar draws its own bands: the tabs on the app
            // background, the ribbon on a panel's (see `chrome.rs`).
            egui::Panel::top("toolbar")
                .frame(egui::Frame::new().fill(palette.app_bg))
                .show_separator_line(false)
                .show(ui, |ui| self.toolbar(ui));
        }
        // The status bar runs along the bottom, under the dock (V22).
        if has_project && self.appearance.status_bar {
            egui::Panel::bottom("status bar")
                .exact_size(status_bar::HEIGHT)
                .frame(
                    egui::Frame::new()
                        .fill(palette.app_bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| self.status_bar(ui));
        }
        // The mode rail down the left, under the toolbar (layout A,
        // `ribbon_tabs/modes.rs`).
        if has_project {
            egui::Panel::left("mode rail")
                .exact_size(crate::ribbon_tabs::modes::RAIL_WIDTH)
                .resizable(false)
                .frame(egui::Frame::new().fill(palette.app_bg))
                .show(ui, |ui| self.ribbon_tabs.rail(ui));
            // The right column folded to a strip (`app/fold.rs`).
            self.folded_strip(ui);
        }
        // Every panel is a tab in the docking area, which fills the rest of
        // the window (see `layout.rs`). Each panel acts on what was done in
        // it as soon as it's drawn; the viewport's output is handled below.
        self.viewport_rect = None;
        let mut output = ViewportOutput::default();
        if has_project {
            self.layout.sync_scripts(
                &self.tabs.ids(),
                self.tabs.take_focus(),
                self.tabs.active_id(),
            );
            self.layout.keep_a_document();
            self.layout.remember_homes();
            // Taken out while it's drawn, so the panels can borrow the app.
            let mut dock = self.layout.take_dock();
            dock.translations.tab_context_menu.eject_button = "Float in New Window".to_owned();
            let dock_id = floating::main_area(self.layout.dock_generation);
            let dock_rect = ui.available_rect_before_wrap();
            let mut viewer = DockViewer {
                app: self,
                render_state,
                viewport: &mut output,
                visuals: ctx.global_style().visuals.clone(),
                ctx: ctx.clone(),
                floating: None,
                tab_rects: Vec::new(),
            };
            egui_dock::DockArea::new(&mut dock)
                .id(dock_id)
                .style(layout::style(
                    &ctx.global_style(),
                    &palette,
                    ctx.pixels_per_point(),
                ))
                .show_leaf_collapse_buttons(false)
                .show_leaf_close_all_buttons(false)
                .show_inside(ui, &mut viewer);
            let tab_rects = std::mem::take(&mut viewer.tab_rects);
            drop(viewer);
            if layout::dock_chrome::decorate(ui, &mut dock, &tab_rects) {
                ctx.request_repaint();
            }
            let fold = Self::fold_button(ui, &dock);
            if self.layout.restore_dock(dock) {
                ctx.request_repaint();
            }
            if fold && self.layout.fold() {
                ctx.request_repaint();
            }
            if std::mem::take(&mut self.pending_close_scene) {
                self.layout.close_scene();
            }
            if std::mem::take(&mut self.pending_open_scene) {
                self.layout.open(Pane::Scene);
                ctx.request_repaint();
            }
            self.after_main_dock(ctx);
            self.slid_panel(ctx, render_state, &mut output, dock_rect);
            self.floating_windows(ctx, render_state, &palette);
            // Quick Look (`asset_browser/look.rs`), after the panels, so a
            // 3D tile under the mouse takes Space first.
            self.asset_browser.quick_look_window(ctx);
            // Play in its own window: the game's viewport is drawn there.
            if let Some(game) = self.game_window_frame(ctx, render_state) {
                output = game;
            }
            if let Some(command) = self.pending_command.take() {
                self.run_console_command(&command);
                // The panels were drawn before it ran.
                ctx.request_repaint();
            }
            self.poll_toolbox_background(ctx);
        } else if self.character_workspace.is_some() {
            self.character_workspace_ui(ui, render_state);
        } else if !self.character_opening_ui(ui, render_state) {
            self.start_screen(ui, render_state);
        }
        if let Some(clicked) = output.clicked.take() {
            if self.tool == Tool::Paint
                && !self.playing()
                && let Some(part) = clicked.part
                && self.world.get(part).is_some_and(|i| {
                    i.property("Color").is_some() && i.property("Position").is_some()
                })
            {
                self.paint_clicked(part);
            }
            let dropped = clicked
                .part
                .is_some_and(|part| self.material_dropper_clicked(part));
            let piece = clicked
                .scattered
                .and_then(|part| self.scatter_piece_of(part));
            if let Some(plant) = clicked.plant {
                self.picked_junction = None;
                self.select_plant_clicked(plant, clicked.modifiers);
            } else if let Some(piece) = piece {
                self.picked_junction = None;
                self.select_piece_clicked(piece, clicked.modifiers);
            } else if !dropped && !(self.tool == Tool::Select && self.junction_clicked(&clicked)) {
                self.picked_junction = None;
                self.plants_part_clicked(clicked.modifiers);
                self.select_clicked(clicked.part, clicked.modifiers, None, clicked.keep_group);
                self.plants_follow_selection();
            }
            // The panels were already drawn this frame, so draw again to
            // show the new selection there.
            ctx.request_repaint();
        }
        if let Some(boxed) = output.boxed.take() {
            let (plants, grass, mode) = (boxed.plants.clone(), boxed.grass.clone(), boxed.mode);
            let pieces = boxed.pieces.clone();
            self.select_boxed(boxed);
            self.select_boxed_plants(plants, mode);
            self.select_boxed_pieces(&pieces, mode);
            self.remove_area_boxed(grass, mode);
            ctx.request_repaint();
        }
        if let Some(drag) = output.plant_drag.take() {
            self.drag_plants(drag);
            ctx.request_repaint();
        }
        if let Some(drag) = output.piece_drag.take() {
            self.drag_pieces(drag);
            ctx.request_repaint();
        }
        if let Some(pointer) = output.terrain.take() {
            if self.scatter_brushing() {
                self.scatter_pointer(pointer);
            } else {
                self.terrain_pointer(pointer);
            }
            ctx.request_repaint();
        }
        if let Some(pick) = output.surface.take() {
            self.constraint_surface(pick);
            ctx.request_repaint();
        }
        if let Some(action) = output.measure.take() {
            self.measure_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.pull.take() {
            self.pull_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.face_tool.take() {
            self.face_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.guide_tool.take() {
            self.guide_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.road_tool.take() {
            self.road_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.lane_line.take() {
            self.lane_line_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.line_tool.take() {
            self.line_tool_action(action);
        }
        if let Some(station) = output.station_drag.take() {
            self.drag_station(station);
            ctx.request_repaint();
        }
        if let Some(action) = output.utility_line.take() {
            self.utility_line_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.spline.take() {
            self.spline_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.plan.take() {
            self.plan_action(action);
            ctx.request_repaint();
        }
        if let Some(action) = output.sketch.take() {
            self.sketch_action(action);
            ctx.request_repaint();
        }
        if let Some(mouse) = output.plugin_mouse.take() {
            self.plugin_mouse(mouse);
        }
        if let Some(moved) = output.plugin_handle.take() {
            if moved.plugin == intersections::CORNER_HANDLES {
                self.drag_junction_corner(moved);
            } else {
                self.drag_plugin_handle(moved);
            }
            ctx.request_repaint();
        }
        if let Some(edit) = output.light_edit.take() {
            self.drag_light_handle(edit);
            ctx.request_repaint();
        }
        if let Some(drop) = output.light_drop.take() {
            self.place_light(drop);
            ctx.request_repaint();
        }
        if std::mem::take(&mut output.piece_drop) {
            if self.transit.placing_station.is_some() {
                self.place_station();
            } else {
                self.place_armed_piece(ctx);
            }
            ctx.request_repaint();
        }
        if let Some(aim) = output.light_aim.take() {
            self.aim_light(aim);
            ctx.request_repaint();
        }
        if output.clicked_grass {
            self.output.info(axcenity_locale::tr(
                "Grass grows here as a layer, so it isn't picked blade by blade. Right-click \
                 it to thin it or take it away here.",
            ));
        }
        if let Some(pick) = output.grass.take() {
            self.grass_picked(pick);
            ctx.request_repaint();
        }
        if let Some(action) = output.wind.take() {
            self.wind_dial_action(action);
            ctx.request_repaint();
        }
        if self.placing.is_some()
            && (self.playing()
                || ctx.input(|input| shortcuts::pressed(input, shortcuts::Action::PutToolDown)))
        {
            self.put_piece_down();
        }
        if self.constraint_tool.is_some()
            && (self.playing()
                || ctx.input(|input| shortcuts::pressed(input, shortcuts::Action::PutToolDown)))
        {
            self.pick_constraint_tool(None);
        }
        self.measure_frame(ctx);
        // In a headset the game's UI is the headset's frames'
        // (`headset_draw`), not this pane's.
        if !self.in_headset() {
            self.take_game_ui(&mut output);
        }
        // An asset let go over the viewport is placed where it was dropped.
        if let Some(target) = output.drop.filter(|target| target.released) {
            if let Some(payload) = egui::DragAndDrop::take_payload::<AssetPayload>(ctx) {
                self.drop_asset(&payload.0, Some(target));
                ctx.request_repaint();
            } else if let Some(card) =
                egui::DragAndDrop::take_payload::<crate::toolbox_panel::CardDrag>(ctx)
            {
                // A Toolbox card: got first, then placed there (G1).
                self.drop_toolbox_card(ctx, &card, target);
                ctx.request_repaint();
            } else if let Some(piece) =
                egui::DragAndDrop::take_payload::<place_browser::PiecePayload>(ctx)
            {
                // A piece from the Place panel, stood where it was let go.
                self.drop_piece(ctx, piece.0, target.point);
                ctx.request_repaint();
            }
        }
        if let Some(edit) = output.drag {
            self.dragged_parts = edit.parts.iter().map(|(id, _)| *id).collect();
            self.last_drag = Some(edit.clone());
            if self.sequence_previewing() {
                // Tried on the Sequencer's preview: temporary, or keyed
                // with Record on.
                let objects = self.selection_roots();
                self.sequence_edit(edit.parts, &objects);
            } else if !self.drag_point_handles(&edit.parts) {
                self.apply_drag(edit);
            }
            // The viewport was drawn before this change, so draw it again.
            ctx.request_repaint();
        }
        if let Some(edit) = output.ui_drag {
            self.apply_ui_drag(edit);
            ctx.request_repaint();
        }
        if output.drag_cancelled {
            if self.cancel_point_handles() {
                self.dragged_parts.clear();
            } else {
                self.cancel_drag();
            }
            ctx.request_repaint();
        }
        if output.drag_released {
            self.let_go_point_handles();
        }
        if let Some(rect) = self.viewport_rect {
            self.tool_panel(ctx, rect);
            self.floor_plan_panel(ctx, rect);
            self.terrain_pill(ctx, rect);
            self.transit_pill(ctx, rect);
            self.ferry_pill(ctx, rect);
            self.sketch_panel(ctx, rect);
            self.physics_drop_panel(ctx, rect);
            self.section_panel(ctx, rect);
            self.lane_lines_panel(ctx, rect);
            self.copy_array_label(ctx, rect);
        }

        // A move let go with Ctrl held leaves the original and puts a copy
        // there, in the move's undo step's place (before it's sealed).
        if output.drag_copy {
            self.copy_dragged();
        }
        if output.drag_released || output.drag_cancelled {
            self.last_drag = None;
        }
        // A drag or a typed value is one undo step: it ends when the mouse
        // is let go and no text box is being typed in.
        let busy = ctx.egui_is_using_pointer() || ctx.egui_wants_keyboard_input();
        if output.drag_released || (!busy && !self.viewport.is_dragging()) {
            self.history.seal();
            self.ui_drag_baselines.clear();
        }
        // Join Surfaces welds what the drag left touching, once it's let go.
        if output.drag_released {
            self.note_exact_step();
            let moved = std::mem::take(&mut self.dragged_parts);
            if self.snap.join {
                self.join_surfaces(&moved);
            }
            self.copy_run_after_drag();
        }

        // Models that couldn't be loaded, found while drawing or playing.
        let model_errors = self.assets.take_errors();
        if !model_errors.is_empty() {
            for error in model_errors {
                self.output.error_repeating(error);
            }
            // Output was already drawn this frame.
            ctx.request_repaint();
        }

        if self.version_history.open {
            self.version_window(ctx);
        }
        self.input_window(ctx);
        self.collision_groups_window(ctx);
        self.animator_inspector_window(ctx);
        self.probe_bake_window(ctx);
        self.custom_material_window(ctx);
        self.group_mesh_window(ctx);
        self.print_window(ctx);
        self.overlaps_window(ctx);
        self.photo_match_window(ctx);
        self.save_layout_dialog(ctx);
        self.references_window(ctx);
        self.phases_window(ctx);
        self.unsaved_changes_prompt(ctx);
        self.upgrade_prompt(ctx);
        self.update_scripts_prompt(ctx);
        self.maps_prompt(ctx);
        self.delete_script_prompt(ctx);
        self.attach_script_prompt(ctx);
        self.sky_prompt(ctx);
        self.autorecover_prompt(ctx);
        self.autorecover_frame();
        self.save_template_dialog(ctx);
        self.road_kind_dialog(ctx);
        self.import_dropped(ctx);
        self.import_prompt(ctx, render_state);
        self.ribbon_tab_editor(ctx);
        self.start_thumbnail(render_state);
        self.start_panorama(render_state);
        if self.learn_open && self.project.is_some() {
            let folder = self.project.as_ref().map(|project| project.folder.clone());
            let playing = self.playing();
            self.start.set_insert_target(self.tabs.insert_target());
            if let Some(sample) =
                self.start
                    .learn_window(ctx, &mut self.learn_open, folder.as_deref(), playing)
            {
                self.request_and_go_ahead(ctx, Discard::OpenSample(sample));
            }
            // The API Reference's Insert button (scripting P2 PR 5).
            if let Some(code) = self.start.take_insert()
                && let Some(path) = self.tabs.insert_lines(&code)
            {
                let name = path.rsplit('/').next().unwrap_or(&path).to_owned();
                self.output
                    .info(format!("Inserted the example into {name}"));
            }
        }
        if self.about_open
            && let Some(brand) = &self.brand
        {
            self.about_open = start::about(ctx, brand, self.adapter.as_deref());
        }
        self.graphics_benchmark_frame(ctx, render_state);
        self.movie_frame(ctx, render_state);
        self.follow_sound_preview();
        self.updates_frame();
        self.update_install_frame();
        self.settings_window(ctx);
        self.recovered_changes_window(ctx);
        self.join_requests_window(ctx);
        self.collab_setup_windows(ctx);
        self.repo_ui_frame(ctx);
        self.asset_libraries_frame(ctx);
        self.voices_frame(ctx);
        self.cloud_frame(ctx);
        self.team_board_frame(ctx);
        let textures = self.assets.texture_progress().map(|progress| {
            let file = progress.current.rsplit('/').next().unwrap_or_default();
            toast::Busy {
                text: format!(
                    "Loading textures {} of {}: {file}",
                    progress.done + 1,
                    progress.total
                ),
                fraction: progress.done as f32 / progress.total.max(1) as f32,
            }
        });
        self.export_model_frame(ctx);
        self.underlay_frame();
        let building = self.build_game_frame(ctx);
        let browser = self.browser_play_frame(ctx);
        let busy = building
            .or(browser)
            .or_else(|| self.engine_busy())
            .or(textures);
        self.place_busy(busy);
        let offer = self.toasts.show(ctx);
        self.follow_offer(offer);
        self.cover_while_finishing(ctx);
        theme::paint_crossfade(ctx);
    }
}

#[cfg(test)]
mod accessibility_tests;
#[cfg(test)]
mod advisor_tests;
#[cfg(test)]
mod agent_tests;
#[cfg(test)]
mod anim_drawer_tests;
#[cfg(test)]
mod anim_transport_tests;
#[cfg(test)]
mod animator_inspector_tests;
#[cfg(test)]
mod asset_fix_tests;
#[cfg(test)]
mod asset_refs_tests;
#[cfg(test)]
mod attribute_tests;
#[cfg(test)]
mod autorecover_tests;
#[cfg(test)]
mod bake_meshes_tests;
#[cfg(test)]
mod behavior_tree_tests;
#[cfg(test)]
mod block_undo_tests;
#[cfg(test)]
mod bookmark_tests;
#[cfg(test)]
mod box_select_tests;
#[cfg(test)]
mod box_tree_line_tests;
#[cfg(test)]
mod building_tests;
#[cfg(test)]
mod camera_tests;
#[cfg(test)]
mod character_posing_tests;
#[cfg(test)]
mod constraint_tests;
#[cfg(test)]
mod copy_array_tests;
#[cfg(test)]
mod copy_drag_tests;
#[cfg(test)]
mod data_table_tests;
#[cfg(test)]
mod dev_console_tests;
#[cfg(test)]
mod dialogue_tests;
#[cfg(test)]
mod documents_tests;
#[cfg(test)]
mod door_details_tests;
#[cfg(test)]
mod door_styles_tests;
#[cfg(test)]
mod garage_doors_tests;
#[cfg(test)]
mod opening_grilles_tests;
#[cfg(test)]
mod back_to_wall_tests;
#[cfg(test)]
mod at_table_tests;
#[cfg(test)]
mod place_furniture_tests;
#[cfg(test)]
mod set_objects_tests;
#[cfg(test)]
mod drop_to_surface_tests;
#[cfg(test)]
mod exact_tests;
#[cfg(test)]
mod explorer_keys_tests;
#[cfg(test)]
mod face_tool_tests;
#[cfg(test)]
mod feedback_tests;
#[cfg(test)]
mod find_tests;
#[cfg(test)]
mod fit_to_face_tests;
#[cfg(test)]
mod floor_plan_panel_tests;
#[cfg(test)]
mod floor_plan_tests;
#[cfg(test)]
mod plan_pick_tests;
#[cfg(test)]
mod fracture_tests;
#[cfg(test)]
mod game_tests_tests;
#[cfg(test)]
mod game_ui_tests;
#[cfg(test)]
mod grass_edge_tests;
#[cfg(test)]
mod graph_zoom_tests;
#[cfg(test)]
mod graphics_benchmark_tests;
#[cfg(test)]
mod guide_snapshots;
#[cfg(test)]
mod guide_steps;
#[cfg(test)]
mod guides_tests;
#[cfg(test)]
mod health_tests;
#[cfg(test)]
mod ik_tests;
#[cfg(test)]
mod import_preset_tests;
#[cfg(test)]
mod imported_clip_tests;
#[cfg(test)]
mod insert_place_tests;
#[cfg(test)]
mod inspector_tests;
#[cfg(test)]
mod joint_tests;
#[cfg(test)]
mod layers_tests;
#[cfg(test)]
mod live_script_tests;
#[cfg(test)]
mod mover_tests;
#[cfg(test)]
mod movie_tests;
#[cfg(test)]
mod multi_edit_tests;
#[cfg(test)]
mod navigation_tests;
#[cfg(test)]
mod next_step_tests;
#[cfg(test)]
mod object_script_tests;
#[cfg(test)]
mod open_tests;
#[cfg(test)]
mod opener_tests;
#[cfg(test)]
mod option_picture_tests;
#[cfg(test)]
mod organize_tests;
#[cfg(test)]
mod palette_tests;
#[cfg(test)]
mod editor_overview;
#[cfg(test)]
mod first_jobs_walk;
#[cfg(test)]
mod panel_gallery;
#[cfg(test)]
mod phases_tests;
#[cfg(test)]
mod photo_match_tests;
#[cfg(test)]
mod plan_drawing_tests;
#[cfg(test)]
mod plan_drawn_roof_tests;
#[cfg(test)]
mod plan_materials_tests;
#[cfg(test)]
mod roof_trim_rows_tests;
#[cfg(test)]
mod plan_vents_tests;
#[cfg(test)]
mod plan_presets_tests;
#[cfg(test)]
mod plan_print_tests;
#[cfg(test)]
mod plan_sketch_tests;
#[cfg(test)]
mod plan_tool_icon_tests;
#[cfg(test)]
mod plant_selection_tests;
#[cfg(test)]
mod play_tests;
#[cfg(test)]
mod plugin_api3_tests;
#[cfg(test)]
mod plugin_tests;
#[cfg(test)]
mod porch_options_tests;
#[cfg(test)]
mod posing_tests;
#[cfg(test)]
mod prefab_tests;
#[cfg(test)]
mod pull_tests;
#[cfg(test)]
mod ribbon_editor_tests;
#[cfg(test)]
mod ribbon_picture_tests;
#[cfg(test)]
mod intersections_tests;
#[cfg(test)]
mod road_change_ground_tests;
#[cfg(test)]
mod undo_pieces_tests;
#[cfg(test)]
mod road_join_drag_tests;
#[cfg(test)]
mod road_route_tests;
#[cfg(test)]
mod road_ground_tests;
#[cfg(test)]
mod road_laying_tests;
#[cfg(test)]
mod road_segments_tests;
#[cfg(test)]
mod road_edit_buttons_tests;
#[cfg(test)]
mod point_keys_tests;
#[cfg(test)]
mod road_structures_project_tests;
#[cfg(test)]
mod road_ghost_tests;
#[cfg(test)]
mod road_join_tests;
#[cfg(test)]
mod road_kinds_ground_tests;
#[cfg(test)]
mod road_lift_tests;
#[cfg(test)]
mod road_pick_tests;
#[cfg(test)]
mod road_panel_tests;
#[cfg(test)]
mod roads_tests;
#[cfg(test)]
mod lane_lines_tests;
#[cfg(test)]
mod round_trip_tests;
#[cfg(test)]
mod scene_folds_tests;
#[cfg(test)]
mod scene_tools_tests;
#[cfg(test)]
mod search_tests;
#[cfg(test)]
mod sketch_make_tests;
#[cfg(test)]
mod tool_panel_tests;
#[cfg(test)]
mod sketch_tests;
#[cfg(test)]
mod spline_content_tests;
#[cfg(test)]
mod spline_tests;
#[cfg(test)]
mod street_kit_tests;
#[cfg(test)]
mod utility_line_tests;
#[cfg(test)]
mod transit_lines_tests;
#[cfg(test)]
mod transit_pill_tests;
#[cfg(test)]
mod transit_land_tests;
#[cfg(test)]
mod transit_extend_tests;
#[cfg(test)]
mod transit_station_card_tests;
#[cfg(test)]
mod transit_room_tests;
#[cfg(test)]
mod transit_train_card_tests;
#[cfg(test)]
mod transit_ferry_tests;
#[cfg(test)]
mod transit_ferry_bar_tests;
#[cfg(test)]
mod transit_loose_train_tests;
#[cfg(test)]
mod airliner_tests;
#[cfg(test)]
mod quick_house_tests;
#[cfg(test)]
mod style_picture_tests;
#[cfg(test)]
mod surface_paint_tests;
#[cfg(test)]
mod template_tests;
#[cfg(test)]
mod landing_tests;
#[cfg(test)]
mod coin_tests;
#[cfg(test)]
mod title_screen_tests;
#[cfg(test)]
mod game_result_tests;
#[cfg(test)]
mod terrain_object_tests;
#[cfg(test)]
mod terrain_path_tests;
#[cfg(test)]
mod hover_steady_tests;
#[cfg(test)]
mod tool_window_tests;
#[cfg(test)]
mod tour_snapshots;
#[cfg(test)]
mod welcome_tests;

#[cfg(test)]
mod breakable_tests;
#[cfg(test)]
mod collab_handoff_tests;
#[cfg(test)]
mod collab_project_tests;
#[cfg(test)]
mod collab_repo_tests;
#[cfg(test)]
mod collab_scenario_tests;
#[cfg(test)]
mod collab_setup_tests;
#[cfg(test)]
mod collab_trust_tests;
#[cfg(test)]
mod decal_tests;
#[cfg(test)]
mod environment_tests;
#[cfg(test)]
mod group_mesh_tests;
#[cfg(test)]
mod level_tests;
#[cfg(test)]
mod make_drivable_tests;
#[cfg(test)]
mod mechanism_tests;
#[cfg(test)]
mod model_studio_tests;
#[cfg(test)]
mod properties_show_tests;
#[cfg(test)]
mod ragdoll_tests;
#[cfg(test)]
mod readme_shots;
#[cfg(test)]
mod relaunch_tests;
#[cfg(test)]
mod rig_tests;
#[cfg(test)]
mod sequencer_tests;
#[cfg(test)]
mod sequencer_transport_tests;
#[cfg(test)]
mod settings_undo_tests;
#[cfg(test)]
mod solid_tests;
#[cfg(test)]
mod state_machine_tests;
#[cfg(test)]
mod strings_tests;
#[cfg(test)]
mod team_board_tests;
#[cfg(test)]
mod team_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_components_tests;
#[cfg(test)]
mod ui_designer_menu_tests;
#[cfg(test)]
mod ui_designer_move_tests;
#[cfg(test)]
mod ui_designer_tests;
#[cfg(test)]
mod ui_graph_tests;
#[cfg(test)]
mod ui_inspector_tests;
#[cfg(test)]
mod ui_layering_tests;
#[cfg(test)]
mod ui_pages_tests;
#[cfg(test)]
mod ui_selection_tests;
#[cfg(test)]
mod ui_styles_tests;
#[cfg(test)]
mod ui_text_style_tests;
#[cfg(test)]
mod undo_budget_tests;
#[cfg(test)]
mod undo_target_tests;
#[cfg(test)]
mod undo_tests;
#[cfg(test)]
mod vehicle_entry_tests;
#[cfg(test)]
mod vehicle_tests;
#[cfg(test)]
mod version_history_tests;
#[cfg(test)]
mod wall_fixtures_tests;
#[cfg(test)]
mod building_lamps_tests;
#[cfg(test)]
mod ceiling_lights_tests;
#[cfg(test)]
mod bay_windows_tests;
#[cfg(test)]
mod balconies_tests;
