//! The 3D viewport: the world drawn by the same renderer as the player, into
//! a texture that egui shows, with a Studio-style camera.
//!
//! Controls: right-drag to look around, WASD to fly, E/Q for up and down,
//! Shift to go slowly, the mouse wheel to zoom toward the focus point,
//! middle-drag to pan, and Alt+left-drag to orbit around the focus point.
//! Shift+wheel, or the wheel while right-dragging, changes the flying speed,
//! and a pop-up in the middle of the viewport shows the new speed.
//!
//! Left-clicking a part selects it, and the selected part gets a blue box:
//! the edges of its sides that face the camera, where nothing hides them.
//! Lights and ParticleEmitters have no shape, so while editing one that
//! stands free (not in a part) shows as an icon where it is, as in Unreal:
//! click one to select it, drag it to move it, and the Move and Rotate
//! handles move and turn it. One inside a part goes with its part. A
//! selected light shows how far it reaches (a SpotLight, its cone; a
//! RectLight, its rectangle and the way it faces).
//! With the Move, Scale or Rotate tool, it also gets handles to drag
//! (see `gizmo.rs`). With any tool, left-dragging a part by its body moves
//! it onto the surface under the mouse (see `placing.rs`).
//!
//! UI is visible as an in-place preview both while editing and during Play.
//! It's drawn over the 3D view, so a click selects the UI element under the
//! mouse before any part. A selected UI element gets an outline and handles
//! to move and resize it, and a drag snaps to other UI edges and centers
//! (see `ui_handles.rs`).
//!
//! With a Terrain Studio brush (see `terrain_studio.rs`), the left button
//! sculpts or paints the terrain instead: the brush shows on the ground
//! under the mouse, and nothing is selected or dragged. The camera works
//! as always (right-drag, Alt+left-drag, the wheel, WASD).
//!
//! While editing, Splines are drawn as their curves; clicking one edits its
//! points (see `splines.rs`): drag a point along the surfaces under the
//! mouse, or Alt-drag one to add a point after it.
//!
//! During Play there's no tool: the camera and selecting still work, but
//! nothing can be dragged. View > Overlays can draw collider wireframes,
//! recent script raycasts, Size boxes and spatial-sound markers on top;
//! they do not change the world, and the player never draws them.

use axcenity_locale::{tr, tr_args};
use std::time::Instant;

use axcenity_assets::Assets;
use axcenity_core::{ClassName, Instance, InstanceId, Value, World};
use axcenity_render::TextureRenderer;
use axcenity_render::glam::{Mat4, Quat, Vec3};
use axcenity_render::wgpu;
use axcenity_scene::{
    FlyCamera, LightMarker, MarkerKind, MoveKeys, Particles, PlantRef, TerrainCache,
};
use axcenity_script::DebugRay;
use axcenity_ui::{Stylesheet, UiLayout, UiRect};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use crate::angular;
use crate::gizmo::{self, Drag, Handle, Modes, PartValues, Pose, Snap, Tool};
use crate::placing::PlaceDrag;
use crate::profiler::RenderCost;
use crate::scene_folds;
use crate::screen::Screen;
use crate::snapping;
use crate::theme::{self, icons};
use crate::ui_handles::{self, Grip, Handles, UiDrag, UiDragEdit};

mod acoustics_view;
pub mod angle_arc;
pub mod annotations;
pub mod box_filter;
mod box_select;
pub mod clearance;
pub mod exact;
pub mod face_tool;
pub mod floor_plan;
mod game_input;
pub mod ghost;
mod grid;
pub mod guide_tool;
mod headset;
mod input;
#[cfg(test)]
pub(crate) use input::line_train_model;
pub mod lane_lines;
mod legend;
mod light_handles;
mod light_place;
mod grass_menu;
pub mod measure;
mod move_overlay;
mod overlays;
mod piece_place;
mod plants;
mod scatter_pieces;
mod plugin_drawings;
mod plugin_handles;
mod probe_overlay;
pub mod pull;
pub(crate) mod ray_badge;
pub mod road;
pub mod road_draw;
pub mod section;
mod skeleton_overlay;
pub mod sketch;
mod streaming_overlay;
pub mod sun_path;
pub mod typed_line;
pub mod underlay;
pub mod utility_line;
pub mod line_tool;
pub use box_select::{BoxMode, BoxSelected};
pub use headset::HeadsetScene;
pub use grass_menu::GrassPick;
pub use light_handles::{LightAim, LightEdit};
pub use light_place::{LightDrop, placement_under as light_placement_under};
#[cfg(test)]
pub(crate) use light_place::reach_on_surface;
pub use plants::{PlantDrag, same_plant};
pub(crate) use scatter_pieces::scatter_of;
pub use scatter_pieces::PieceDrag;
pub use plugin_handles::HandleMove;
pub mod paper;
mod view_cube;
mod view_mode;
mod segment_bar;
mod wind_dial;
use overlays::*;
pub(crate) use overlays::{paint_agent_paths, paint_physics};
pub use view_mode::ViewMode;
pub use wind_dial::WindDialAction;

/// Where the camera starts, looking at the origin (the same as the player).
const START_CAMERA_POSITION: Vec3 = Vec3::new(12.0, 8.0, 16.0);
/// After a long pause, don't jump the camera by the whole pause; treat the
/// frame as at most this long.
const MAX_FRAME_SECONDS: f32 = 0.1;
/// Zoom per point of scrolling. One wheel notch is 40 points, which moves
/// about a fifth of the way to the focus point.
const ZOOM_PER_POINT: f32 = 0.005;
/// One mouse wheel notch, in egui's scroll points. Each notch is one step of
/// `FlyCamera::change_speed` (20% faster or slower).
const POINTS_PER_NOTCH: f32 = 40.0;
/// How long the speed pop-up stays fully visible after the last change,
/// then how long it takes to fade out, in seconds.
const POPUP_SECONDS: f64 = 1.0;
const POPUP_FADE_SECONDS: f64 = 0.4;
/// The selection box: a bright blue, like Studio's, that stands out against
/// the sky and most part colors.
const SELECTION_COLOR: egui::Color32 = crate::theme::overlay::SELECTED;
const SELECTION_WIDTH: f32 = 2.0;
/// The outline of parts about to be placed.
const PREVIEW_COLOR: egui::Color32 = crate::theme::overlay::PREVIEW;
/// A light's icon, in points, the same size however far away the light is.
const LIGHT_ICON_RADIUS: f32 = 13.0;
/// Hide terrain collider chunks farther than this from the camera.
const TERRAIN_OVERLAY_DISTANCE: f32 = 200.0;
/// Collider wireframes: solid (green) and sensors (amber).
const COLLIDER_COLOR: egui::Color32 = egui::Color32::from_rgb(80, 220, 120);
const SENSOR_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 180, 60);
/// Size boxes, distinct from the collider shape.
const BOUNDS_COLOR: egui::Color32 = egui::Color32::from_rgb(180, 120, 255);
/// Script raycasts and the point they hit.
const RAY_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 220, 80);
const RAY_HIT_COLOR: egui::Color32 = crate::theme::overlay::WARNING;
/// Spatial sound sources.
const EMITTER_COLOR: egui::Color32 = egui::Color32::from_rgb(90, 200, 255);
const EMITTER_ICON_RADIUS: f32 = 11.0;
/// Navigation mesh cells are filled this close to the camera; its edges
/// are drawn out to the terrain overlay distance.
const NAV_FILL_DISTANCE: f32 = 80.0;
const NAV_EDGE_COLOR: egui::Color32 = egui::Color32::from_rgb(40, 230, 210);
/// The culling overlay: bounds drawn (green) and culled (red), and the
/// frozen view's edges out to `FROZEN_VIEW_LENGTH` units.
const CULL_DRAWN_COLOR: egui::Color32 = egui::Color32::from_rgb(110, 230, 120);
const CULL_CULLED_COLOR: egui::Color32 = crate::theme::overlay::WARNING;
const FROZEN_VIEW_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 220, 80);
const FROZEN_VIEW_LENGTH: f32 = 60.0;
/// The Agent Paths overlay: what's left of each agent's path.
const AGENT_PATH_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 150, 40);
/// Contact points and their push (roadmap G15).
const CONTACT_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 90, 200);
/// The Water overlay's points under water and their pushes (AP1e), and
/// those above the surface.
const WATER_COLOR: egui::Color32 = egui::Color32::from_rgb(60, 220, 255);
const DRY_POINT_COLOR: egui::Color32 = egui::Color32::from_rgb(150, 150, 150);
/// A moving body's center of mass while it's simulated.
const AWAKE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 200, 60);
/// A body rapier has put to sleep.
const ASLEEP_COLOR: egui::Color32 = egui::Color32::from_rgb(120, 160, 255);

/// A left click in the viewport, with the UI element or part under the
/// mouse (`None` for empty space, which clears the selection). Starting to
/// drag something by its body counts as clicking it, so it gets selected.
pub struct Clicked {
    pub part: Option<InstanceId>,
    /// The plant on a terrain under the mouse instead of a part (trees,
    /// bushes, rocks and props painted or placed by scatter rules), which
    /// selects it.
    pub plant: Option<PlantRef>,
    /// One tree, bush or rock of a tree line or scatter (a SplineScatter's
    /// piece) under the mouse, which selects that one, not the line.
    pub scattered: Option<InstanceId>,
    /// Ctrl, Shift and the other modifier keys held for this click.
    pub modifiers: egui::Modifiers,
    /// True when a selected part was grabbed to drag the whole selection,
    /// which keeps the rest of the selection.
    pub keep_group: bool,
    /// Where on the part the click landed (a road's, to find the junction
    /// clicked), when a part was hit.
    pub at: Option<Vec3>,
}

/// What's being dragged in the Scene view (see `Viewport::dragged`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dragged {
    /// A Move, Resize or Rotate handle.
    Handle(Handle),
    /// The pivot point, in Edit Pivot.
    Pivot,
    /// A part, a light or an emitter, by its body.
    Body,
    /// A UI element.
    Ui,
}

/// What a drag in the viewport does to a part, which names its undo step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragKind {
    Move,
    Resize,
    Rotate,
    Pivot,
}

impl DragKind {
    pub fn of(handle: Handle) -> DragKind {
        match handle {
            Handle::Move(_) => DragKind::Move,
            Handle::Scale(..) | Handle::ScaleUniform => DragKind::Resize,
            Handle::Rotate(_) => DragKind::Rotate,
        }
    }
}

/// New property values for the parts being dragged (by a body or a handle).
#[derive(Clone, Debug, PartialEq)]
pub struct DragEdit {
    pub kind: DragKind,
    /// Each part changed, with its new values. The last selected part is last.
    pub parts: PartValues,
}

/// What happened in the viewport this frame.
#[derive(Default)]
pub struct ViewportOutput {
    pub clicked: Option<Clicked>,
    /// A UI button clicked during Play, delivered to LocalScripts next frame.
    pub activated: Option<InstanceId>,
    /// The mouse's buttons, movement and wheel and touches over the
    /// viewport during Play, for the game's input.
    pub game_input: Vec<axcenity_core::input::InputEvent>,
    /// `MouseEnter`, `MouseLeave` and buttons' sounds from this frame's UI.
    /// The app passes them to the game during Play, and drops them otherwise.
    pub ui_events: Vec<axcenity_ui::UiEvent>,
    /// A TextBox clicked during Play. The app gives it keyboard focus.
    pub text_box: Option<InstanceId>,
    /// The viewport was clicked during Play, including a click on empty space.
    pub viewport_clicked: bool,
    /// Page and billboard problems from this frame's layout.
    pub ui_warnings: Vec<String>,
    /// ScrollingFrames scrolled during Play by the wheel, a bar or a drag:
    /// the `CanvasPosition` the app sets on each in the game.
    pub scrolled: Vec<(InstanceId, axcenity_core::Vector2)>,
    /// Widgets changed during Play by the pointer (a Slider dragged, a
    /// Toggle flipped, a Dropdown's option picked): the `Value` the app sets
    /// on each in the game.
    pub widget_values: Vec<(InstanceId, axcenity_core::Value)>,
    pub drag: Option<DragEdit>,
    /// The selected plants being dragged along the ground.
    pub plant_drag: Option<PlantDrag>,
    /// The selected pieces of tree lines being dragged across the ground.
    pub piece_drag: Option<PieceDrag>,
    /// A UI element being moved or resized.
    pub ui_drag: Option<UiDragEdit>,
    /// True on the frame a drag is let go, which ends that drag's undo step.
    pub drag_released: bool,
    /// With `drag_released`: Ctrl was held as a move was let go, so it
    /// copies (`EditorApp::copy_dragged`).
    pub drag_copy: bool,
    /// True on the frame Escape stops a drag: its undo step is taken back,
    /// so what it moved goes back where it was.
    pub drag_cancelled: bool,
    /// Where something dragged from another panel (an asset) would land,
    /// while it's over the viewport.
    pub drop: Option<DropTarget>,
    /// The mouse over the terrain being brushed, while a Terrain Studio
    /// brush is on.
    pub terrain: Option<TerrainPointer>,
    /// With the Constraint tool on: the part surface clicked, if any.
    pub surface: Option<SurfacePick>,
    /// With the Measure tool on: a point clicked, or the path closed or
    /// ended (`measure.rs`).
    pub measure: Option<measure::MeasureAction>,
    /// With the Pull tool on: a face pulled, or a typed distance
    /// (`pull.rs`).
    pub pull: Option<pull::PullAction>,
    /// With the Offset tool or Sweep Around on: an outline offset or a
    /// face picked (`face_tool.rs`).
    pub face_tool: Option<face_tool::FaceAction>,
    /// With a guide tool on: a guide placed, or the tool put away
    /// (`guide_tool.rs`).
    pub guide_tool: Option<guide_tool::GuideAction>,
    /// With the Draw Road tool on: a road drawn, or the tool put away
    /// (`road.rs`).
    pub road_tool: Option<road::RoadAction>,
    /// With the Utility line tool on: runs laid along roads, a run's side
    /// flipped, or the tool put away (`utility_line.rs`).
    pub utility_line: Option<utility_line::UtilityLineAction>,
    /// With a transit line's Add stops on: a stop clicked, or adding
    /// stopped (`line_tool.rs`).
    pub line_tool: Option<line_tool::LineToolAction>,
    /// A Station's platforms dragged: move it along a track
    /// (`app/transit_station_card.rs`).
    pub station_drag: Option<InstanceId>,
    /// A Spline's curve or point clicked, or a point dragged or added.
    pub spline: Option<SplineAction>,
    /// With a road selected: one of its painted lines picked, or a picked
    /// stretch's end dragged (`lane_lines.rs`).
    pub lane_line: Option<lane_lines::LaneAction>,
    /// What the Floor Plan tools did to the plan being edited.
    pub plan: Option<floor_plan::PlanAction>,
    /// What the Sketch tools did (sketch modeling).
    pub sketch: Option<sketch::SketchAction>,
    /// The mouse over the Scene View for the editor's plugins
    /// (`plugin:GetMouse()`), while any run and the game doesn't.
    pub plugin_mouse: Option<axcenity_plugins::MouseInput>,
    /// A plugin handle the user dragged (`plugin:CreateHandle`).
    pub plugin_handle: Option<HandleMove>,
    /// A handle on the selected light dragged (its reach, cone, size).
    pub light_edit: Option<LightEdit>,
    /// With the Lighting tool on, where a click asked for a light.
    pub light_drop: Option<LightDrop>,
    /// With a piece from the Place panel armed, a click asked for it
    /// where the mouse is (`piece_place.rs`).
    pub piece_drop: bool,
    /// The selected light was asked to point at a spot (its right-click
    /// menu's Point at Here).
    pub light_aim: Option<LightAim>,
    /// Remove or Thin grass here was picked from a right click on grass.
    pub grass: Option<GrassPick>,
    /// A plain left click landed on grass, which isn't picked blade by
    /// blade: the bottom bar says how to thin it.
    pub clicked_grass: bool,
    /// What drawing the scene took, for the Profiler.
    pub render: Option<RenderCost>,
    /// Materials whose surface shaders didn't compile, each once, for the
    /// Output window.
    pub shader_errors: Vec<axcenity_render::ShaderError>,
    /// The wind dial was dragged, scrolled or hidden.
    pub wind: Option<WindDialAction>,
    /// A selection box (Ctrl+Alt+left-drag) was let go: what it reached.
    pub boxed: Option<BoxSelected>,
}

/// A Terrain Studio brush, as the viewport shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TerrainBrush {
    pub terrain: InstanceId,
    /// Units from the middle to the rim.
    pub radius: f32,
    /// 0 to 1: how much of the radius fades.
    pub falloff: f32,
    pub square: bool,
    pub color: egui::Color32,
}

/// What a Terrain Studio tool will do to the ground, drawn over it before
/// the click that does it (the Grade tool's ramp or pad; shared rule 9).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TerrainGhost {
    /// Drawn solid: the outline of what's set to the design.
    pub outline: Vec<Vec3>,
    /// Drawn dashed: how far out its sides reach on the ground.
    pub reach: Vec<Vec3>,
    /// Marked with a dot: the clicks.
    pub points: Vec<Vec3>,
    /// One line by the cursor: its size and the earth it moves, or why it
    /// can't be made.
    pub label: String,
    /// False draws it red: it can't be made as it is.
    pub fits: bool,
    /// The earth it digs and builds up (cubic units), for the tool's panel.
    pub earth: Option<(f32, f32)>,
    /// The outline is convex, so it's filled faintly too (a winding
    /// river's isn't).
    pub convex: bool,
}

/// The mouse and left button over the terrain being brushed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TerrainPointer {
    /// The ground under the mouse, if it's over the terrain.
    pub point: Option<Vec3>,
    /// The left button went down this frame (starting a stroke).
    pub pressed: bool,
    /// A stroke is under way: the button went down over the viewport and
    /// hasn't been let go.
    pub down: bool,
    /// The stroke ended this frame.
    pub released: bool,
    /// An Alt+click (no drag; Alt+drag orbits): pick up what's under the
    /// mouse, as an eyedropper (shared building-tool rule 17).
    pub picked: bool,
    pub modifiers: egui::Modifiers,
    /// Seconds since the last frame.
    pub seconds: f32,
}

/// What the mouse did to a Spline while editing (Phase 73).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplineAction {
    /// Its curve was clicked: select it and edit its points.
    Edit(InstanceId),
    /// A point of the Spline being edited was pressed: select it.
    Pick(InstanceId),
    /// The point is dragged to `to`, on the surface under the mouse.
    Move { point: InstanceId, to: Vec3 },
    /// An Alt-drag from `after` was let go at `at`: add a point there.
    Add { after: InstanceId, at: Vec3 },
    /// A road's point is lifted by its height handle to about `y`.
    Lift { point: InstanceId, y: f32 },
    /// A drag of `point` was let go after it moved.
    Moved(InstanceId),
    /// The stretch of the Spline being edited from `start` to the next
    /// point was clicked: select it, or with Shift or Ctrl (`add`) add it
    /// to the stretches selected or take it away.
    Segment { start: InstanceId, add: bool },
    /// The segment bar's Straight (true) or Curve (false): the selected
    /// stretches run straight, or bend through their points.
    Straighten(bool),
    /// The segment bar's Break segment: the selected stretches are taken
    /// out, a road splitting into two there.
    Break,
    /// "Join these two tracks" at the gap between the selected railway's
    /// end and another's ([`ViewportScene::track_join`]).
    JoinTracks,
    /// "Finish the route to …": work out the way to the other road's end
    /// and show it ([`ViewportScene::route`]).
    FinishRoute,
    /// The route shown is built.
    BuildRoute,
    /// The route shown too steep is shown again on the ground shaped to
    /// fit it.
    ShapeRouteGround,
    /// The route shown goes, unbuilt.
    CancelRoute,
    /// A stretch's own button along the road: `act` on the stretches
    /// picked, when `start`'s is one of them, else on `start`'s alone.
    OnStretch { start: InstanceId, act: StretchAct },
}

/// A route from the selected road's end to another road's end
/// (`app/road_route.rs`): where its button or card stands, the other
/// road's name, and once worked out, its strip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RouteView {
    pub at: Vec3,
    /// Either side of the route, past the road's edge, where its card may
    /// stand: the one lower on the screen is used.
    pub aside: [Vec3; 2],
    pub name: String,
    pub outline: Option<road::Reshaping>,
    /// A track's route bending tighter than its line's speed takes: the
    /// speed (km/h) trains slow to on it.
    pub slower: Option<f32>,
    /// A route too steep: shaping the ground to fit, offered or shown,
    /// with how deep it cuts and how high it banks; or why it can't help.
    pub shape: Option<Result<RouteShape, String>>,
}

/// Shaping the ground to fit a route (`app/road_route_ground.rs`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RouteShape {
    /// Shown on the ground shaped, not only offered.
    pub shaped: bool,
    /// The deepest cut and the highest bank, as lengths shown.
    pub cut: String,
    pub bank: String,
}

/// What a button along the road does to its stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StretchAct {
    /// Straight (true) or curved (false).
    Straight(bool),
    /// Taken out: Break here, or Remove at an open Spline's end.
    Break,
}

/// A Spline point held with the left button.
#[derive(Clone, Copy, Debug)]
struct SplineDrag {
    point: InstanceId,
    /// Alt was held as it went down: the drag adds a point.
    add: bool,
    /// Where the surface under the mouse is, once it has moved.
    at: Option<Vec3>,
    /// Held by its height handle: where the point stood as it went down,
    /// and how far it is under the height the mouse points at on the
    /// upright line through it.
    lift: Option<(Vec3, f32)>,
}

/// A point clicked on a part's surface, for the Constraint tool.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePick {
    pub part: InstanceId,
    pub point: Vec3,
    /// Which way the surface faces there, one unit long.
    pub normal: Vec3,
}

/// What's under the mouse while an asset is dragged over the viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropTarget {
    /// The point on the surface under the mouse: a part, or the ground
    /// (the plane at Y = 0), or the camera's focus point if neither.
    pub point: Vec3,
    /// The way that surface faces, one unit long.
    pub normal: Vec3,
    /// The part under the mouse.
    pub part: Option<InstanceId>,
    /// The UI element under the mouse, which is in front of any part.
    pub ui: Option<InstanceId>,
    /// True on the frame the mouse button is let go: drop it there.
    pub released: bool,
}

/// The camera during Play, from the Play session.
#[derive(Clone, Copy, Debug)]
pub struct PlayCamera {
    /// What to draw from.
    pub shown: axcenity_script::CameraView,
    /// Whether the game holds the view (a character controller, or a
    /// script's CameraType), so the fly camera doesn't fly.
    pub holds: bool,
    /// The Camera Instance it looks through, whose lens draws the view
    /// (`scene::look_through_camera`).
    pub through: Option<InstanceId>,
    /// The game's or the sequence's time, which that Camera's ShakeStyle is
    /// drawn at.
    pub shake_at: Option<f64>,
}

/// The chat window during Play (Phase 67): its lines (who said each,
/// `None` for a system message, and what), and the line being typed while
/// it's open.
pub type ChatView = (Vec<(Option<String>, String)>, Option<String>);

pub struct ViewportScene<'a> {
    pub world: &'a World,
    pub assets: &'a Assets,
    pub selected: Option<InstanceId>,
    /// Every selected Instance. `selected` is the last of these, and the one
    /// that gets handles. The others are outlined too.
    pub selection: &'a [InstanceId],
    /// The selected plants on terrains (`viewport/plants.rs`): outlined,
    /// and a drag that starts on one moves them.
    pub plants: &'a [PlantRef],
    /// The selected pieces of tree lines and scatters, as they stand now
    /// (`viewport/scatter_pieces.rs`): outlined, and a drag that starts on
    /// one moves them.
    pub pieces: &'a [InstanceId],
    pub tool: Option<Tool>,
    pub snap: Snap,
    /// The Move, Resize and Rotate tools' options.
    pub modes: Modes,
    /// When true, the handles move and rotate only the selected object's
    /// pivot (`PivotOffset`) without moving its geometry.
    pub edit_pivot: bool,
    /// Outlines of parts about to be placed (the Angular tool's copies).
    pub preview: &'a [Pose],
    /// Particle bursts asked for this frame (`Emit` from scripts, or the
    /// Emission tool's Burst): each emitter and how many.
    pub emits: &'a [(InstanceId, u32)],
    pub stylesheets: &'a [Stylesheet],
    /// The TextBox being typed in during Play, so it gets a focus ring.
    pub focused_text: Option<InstanceId>,
    /// The game's loading screen during Play, drawn over the other UI.
    pub loading_screen: Option<InstanceId>,
    /// The player character's Inventory during Play, whose hotbar is drawn
    /// over the game UI.
    pub hotbar: Option<InstanceId>,
    /// The player's Abilities during Play (Phase 76), for the ability bar.
    pub ability_bar: Vec<axcenity_core::ability::AbilitySlot>,
    /// The active quests during Play (Phase 77), for the quest tracker.
    pub quests: Vec<axcenity_core::dialogue::QuestView>,
    /// The dialogue box during Play, while a dialogue runs (Phase 77).
    pub dialogue: Option<axcenity_core::dialogue::DialogueView>,
    /// Whether the default leaderboard is drawn during Play (Tab hides it).
    pub leaderboard: bool,
    /// The chat window during Play (Phase 67): its lines, and the line
    /// being typed while it's open.
    pub chat: Option<ChatView>,
    /// The ProximityPrompts that show during Play, drawn over the game UI.
    pub prompts: Vec<axcenity_ui::PromptView>,
    /// The game menu is open during Play (`GuiService.MenuIsOpen`), so the
    /// hotbar, chat, leaderboard and prompts aren't drawn over it.
    pub menu_open: bool,
    /// A Sequence with `LockPlayerInput` plays during Play: only the
    /// dialogue box is drawn of the overlays.
    pub cutscene: bool,
    /// The captions during Play, nearest first (`Session::captions`).
    pub captions: Vec<String>,
    /// The cursor over a ClickDetector during Play (a CSS cursor name).
    pub click_cursor: Option<String>,
    /// The Game Console and its `fps` readout during Play (Phase 71),
    /// drawn over everything else.
    pub console: Vec<axcenity_render::UiDrawItem>,
    /// Show every light's reach, not just the selected ones' (View > Light Cones).
    pub light_cones: bool,
    /// Whether the game's Screens (its HUD and menus) are drawn and take
    /// clicks: always in Play; while editing, with Viewport > Game UI on or
    /// an element of a Screen selected (`EditorApp::game_ui_shown`).
    pub game_ui: bool,
    /// While editing, the one Screen drawn with one of its elements
    /// selected (`EditorApp::game_screen_alone`); `None` draws them all.
    pub game_screen_alone: Option<InstanceId>,
    /// Whether the view cube is drawn in the corner while editing.
    pub view_cube: bool,
    /// Whether the wind dial (the Workspace's `GlobalWind`, to see and
    /// drag) is drawn under the view cube while editing.
    pub wind_dial: bool,
    /// How far down from the top what's drawn at the top left (the view
    /// mode legend) starts, below the app's viewport bar.
    pub top_inset: f32,
    /// Whether the ray tracing badge is drawn (Viewport > Ray Tracing Badge).
    pub ray_badge: bool,
    /// Whether the measuring grid is drawn while editing.
    pub grid: bool,
    /// Whether the movement guide (`move_overlay`: the line along a move,
    /// the snap points and the distance) is drawn. Moving works the same
    /// either way.
    pub move_guide: bool,
    /// How solid its lines are, as a multiple of the usual soft look.
    pub grid_strength: f32,
    /// Editor-only visual-debug overlays (View > Overlays).
    pub overlays: OverlayToggles,
    /// What the viewport shows: lit, or a debug view (View > View Mode).
    pub view_mode: ViewMode,
    /// Whether this is the game during Play: world streaming and its
    /// radius only apply then (Phase 80).
    pub playing: bool,
    /// Recent `workspace:Raycast` calls during Play, for the raycast overlay.
    pub debug_rays: &'a [DebugRay],
    /// The navigation mesh, for its overlay.
    pub nav_mesh: Option<&'a axcenity_nav::NavMesh>,
    /// The path each NavigationAgent is walking during Play, from its feet,
    /// for the Agent Paths overlay.
    pub agent_paths: &'a [(InstanceId, Vec<axcenity_core::Vector3>)],
    /// The LightProbeVolumes whose bake was made from a different world,
    /// for the Light Probes overlay.
    pub stale_light_probes: &'a [InstanceId],
    /// The simulation's contacts and bodies during Play, for the Contacts
    /// and Bodies overlays; `None` outside Play or with both off.
    pub physics: Option<&'a axcenity_physics::DebugView>,
    /// Animated MeshParts' poses during Play; `None` draws every model still.
    pub poses: Option<&'a axcenity_scene::Poses>,
    /// Moving parts drawn between physics steps during Play (roadmap G3);
    /// `None` draws every part where the world has it.
    pub blends: Option<axcenity_scene::Blends>,
    /// The player's character during Play while its own camera is too
    /// close to draw it (`play::Session::unseen_character`): left out.
    pub unseen: Option<InstanceId>,
    /// The player's character during Play while its own camera is at its
    /// eyes (`play::Session::headless_character`): its head is drawn only
    /// into shadows.
    pub headless: Option<InstanceId>,
    /// A Terrain Studio brush, which takes the left button while it's on.
    pub terrain_brush: Option<TerrainBrush>,
    /// What the Terrain Studio's tool will make, before the click.
    pub terrain_ghost: Option<&'a TerrainGhost>,
    /// Ground another tool would shape, shown with no brush on: a route's
    /// earthwork while it's shaped to fit (`app/road_route_ground.rs`).
    pub ground_ghost: Option<&'a TerrainGhost>,
    /// The Constraint tool, when it's on: the left button picks part
    /// surfaces instead of selecting or dragging. Holds the first surface
    /// once it's picked, to mark it.
    pub constraint_pick: Option<Option<Vec3>>,
    /// The Measure tool, when it's on: like the Constraint tool, the left
    /// button puts points instead of selecting or dragging.
    pub measure: Option<measure::MeasureView<'a>>,
    /// The Lighting tool, when it's placing a light of this class: the
    /// left button puts one where it's clicked (`light_place.rs`).
    pub light_place: Option<axcenity_core::ClassName>,
    /// A piece from the Place panel armed, by the name it's shown by:
    /// the left button puts one where it's clicked, its ghost following
    /// the mouse (`piece_place.rs`).
    pub piece_place: Option<&'a str>,
    /// Whether the Pull tool is on: the left button pulls faces.
    pub pull: bool,
    /// The face tool on, if one is: the left button offsets or picks faces.
    pub face_tool: Option<face_tool::FaceToolKind>,
    /// The guide tool on, if one is: the left button places guides.
    pub guide_tool: Option<guide_tool::GuideToolKind>,
    /// With the Draw Road tool on, how it draws: what the road being
    /// drawn allows (how wide its strip is drawn, how steep it may climb),
    /// its mode and snaps, and the roads it snaps to. The left button
    /// puts the road's points.
    pub road_tool: Option<road::RoadDrawing<'a>>,
    /// With the Utility line tool on, the roads it can lay runs along. The
    /// left button lays them.
    pub utility_line: Option<&'a [utility_line::RoadSide]>,
    /// The selected transit line's route and stops, drawn in its colour;
    /// with its Add stops on, the left button adds stops.
    pub transit_line: Option<&'a line_tool::LineView>,
    /// What the Clearances overlay draws, while it's on.
    pub clearances: Option<&'a clearance::Clearances>,
    /// How the view is cut open (Model > Measure > Section), if it is:
    /// only while editing, as a game is never cut.
    pub section: Option<section::SectionCut>,
    /// The Spline whose points are being edited: the one selected, or the
    /// one a selected SplinePoint is in.
    pub spline_editing: Option<InstanceId>,
    /// Where the selected road's end and another's lie close (the gap's
    /// middle), and whether they're railways: a "Join these two tracks"
    /// (or roads) button stands there.
    pub track_join: Option<(Vec3, bool)>,
    /// The selected road's route to another road's end: offered, or
    /// worked out and shown (`app/road_route.rs`).
    pub route: Option<RouteView>,
    /// The selected road's painted lines, to pick and change one by one
    /// (`lane_lines.rs`).
    pub lane_lines: Option<lane_lines::LaneView<'a>>,
    /// The FloorPlan the Floor Plan tools edit (`floor_plan::editing`).
    pub floor_plan: Option<InstanceId>,
    /// The Sketch the Sketch tools edit (`sketch::editing`).
    pub sketch: Option<InstanceId>,
    /// While plugins run (outside Play): whether one has the left button
    /// (`plugin:Activate(true)`), which then neither selects nor drags.
    pub plugin_mouse: Option<bool>,
    /// What running plugins draw over the Scene View (`plugin:DrawLine`
    /// and the rest; roadmap G10). Empty during Play.
    pub plugin_drawings: Vec<&'a axcenity_plugins::Drawing>,
    /// Running plugins' handles, each with its plugin's index in the
    /// editor's list. Empty during Play.
    pub plugin_handles: Vec<(usize, &'a axcenity_plugins::Handle)>,
    /// The camera during Play (`Session::shown_camera`, with whether the
    /// game holds the view). A controller's or a script's camera doesn't
    /// move the fly camera, so Stop shows it where it was.
    pub play_camera: Option<PlayCamera>,
    /// This computer's graphics settings (Settings > Graphics).
    pub graphics: &'a axcenity_render::GraphicsSettings,
    /// What other Collaborate members have selected.
    pub others: &'a [MemberSelection],
}

/// Another Collaborate member's selection, as the viewport and Explorer
/// show it.
#[derive(Clone, Debug, PartialEq)]
pub struct MemberSelection {
    pub name: String,
    pub color: egui::Color32,
    pub selection: Vec<InstanceId>,
    /// The Properties field they're dragging, such as "Transparency".
    pub editing: Option<String>,
}

/// Which visual-debug overlays the viewport draws. Off in the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverlayToggles {
    pub colliders: bool,
    pub raycasts: bool,
    pub bounds: bool,
    pub emitters: bool,
    pub nav_mesh: bool,
    pub agent_paths: bool,
    /// Welds and Attachments (selected Attachments always show).
    pub constraints: bool,
    /// During Play: where bodies touch, and how hard (roadmap G15).
    pub contacts: bool,
    /// During Play: each moving body's center of mass, coloured by
    /// whether it's awake or asleep (roadmap G15).
    pub bodies: bool,
    /// During Play: each moving body's buoyancy sample points near water,
    /// with an arrow up as long as the water pushes it (advanced physics
    /// AP1e).
    pub water: bool,
    /// With Workspace streaming on, what streams around the camera, while
    /// editing too (roadmap R16).
    pub streaming: bool,
    /// With Workspace streaming on, leave out what's out of range of the
    /// camera while editing as in Play, so a big world edits as light as it
    /// plays (roadmap R16.3). Not an overlay: `any` leaves it out.
    pub stream_editing: bool,
    /// Every light probe volume's probes, filled with their baked light,
    /// and whether each volume's bake is there and up to date (roadmap R18.1).
    pub light_probes: bool,
    /// Freezes culling where the camera is when it goes on, and outlines
    /// what was drawn and what was culled. Not saved between runs.
    pub culling: bool,
    /// Rigged MeshParts' bones: posed during Play and in the Sequencer's
    /// preview, at rest while editing (AP6).
    pub skeletons: bool,
    /// Floor plans' door swings and widths, and their stairs' risers,
    /// treads and headroom against building limits (`clearance.rs`).
    pub clearances: bool,
}

impl OverlayToggles {
    pub fn any(self) -> bool {
        self.colliders
            || self.raycasts
            || self.bounds
            || self.emitters
            || self.nav_mesh
            || self.agent_paths
            || self.constraints
            || self.contacts
            || self.bodies
            || self.water
            || self.streaming
            || self.light_probes
            || self.culling
            || self.skeletons
            || self.clearances
    }
}

/// What the left button holds, from going down on it until it's let go.
#[derive(Clone, Debug)]
enum Dragging {
    /// A handle of the selected part.
    Handle(Drag),
    /// A handle of the selected part's or Model's pivot in Edit Pivot mode.
    Pivot(gizmo::PivotDrag),
    /// A part, by its body, and the other selected parts that move with
    /// it, each with where it was at the start.
    Body(PlaceDrag, Vec<(InstanceId, Vec3)>),
    /// A UI element, by its body or a handle.
    Ui(Box<UiDrag>),
    /// A free-standing light's or emitter's icon, and the other selected
    /// things that move with it, each with where it was at the start.
    Icon(IconDrag, Vec<(InstanceId, Vec3)>),
}

/// A light or ParticleEmitter dragged by its icon: it follows the mouse
/// across the plane facing the camera that it started in.
#[derive(Clone, Debug)]
struct IconDrag {
    id: InstanceId,
    /// Where it was when the drag started.
    start: Vec3,
    /// From where the plane was grabbed to the light.
    grab_offset: Vec3,
    /// The plane's normal: the way the camera looked when it was grabbed.
    normal: Vec3,
    /// How far it has come, for drawing.
    report: Option<Box<crate::snapping::points::DragReport>>,
}

impl IconDrag {
    /// Where the light goes for the mouse on `ray`, its move snapped to
    /// the move grid on each axis; `None` if the ray misses the plane.
    fn update(&self, ray: axcenity_scene::Ray, snap: &Snap) -> Option<Vec3> {
        let grabbed = self.start - self.grab_offset;
        let along = ray.direction.dot(self.normal);
        if along.abs() < 1e-4 {
            return None;
        }
        let distance = (grabbed - ray.origin).dot(self.normal) / along;
        if distance <= 0.0 {
            return None;
        }
        let moved = ray.at(distance) + self.grab_offset - self.start;
        let moved = Vec3::new(
            snap.units(moved.x),
            snap.units(moved.y),
            snap.units(moved.z),
        );
        Some(self.start + moved)
    }
}

/// What's selected, for dragging.
#[derive(Clone, Copy)]
struct DragSelection<'a> {
    selected: Option<InstanceId>,
    selection: &'a [InstanceId],
    modes: Modes,
    edit_pivot: bool,
}

/// The single selected BasePart or Model whose pivot can be edited or used as
/// a custom transform origin: `(id, base_pose, world_pivot, is_model)`.
pub(crate) fn pivot_target(
    world: &World,
    selection: &[InstanceId],
    selected: Option<InstanceId>,
) -> Option<(InstanceId, Pose, Pose, bool)> {
    if selection.len() > 1 {
        return None;
    }
    let id = selected.or_else(|| selection.first().copied())?;
    let instance = world.get(id)?;
    if axcenity_core::csg::out_of_world(world, id) || world.is_locked(id) {
        return None;
    }
    if instance.class() == ClassName::Model {
        let center = gizmo::model_bbox_center(world, id)?;
        let pivot = gizmo::model_world_pivot(world, id)?;
        let base = Pose {
            position: center,
            rotation: Quat::IDENTITY,
            size: Vec3::ONE,
        };
        return Some((id, base, pivot, true));
    }
    let base = Pose::of(instance)?;
    let pivot = gizmo::part_world_pivot(instance)?;
    Some((id, base, pivot, false))
}

/// The parts the transform tools act on: each selected part, and the parts
/// inside each selected Model or Folder, once each, with the last selected
/// one (or the last part inside it) last. A BuildingGenerator counts (its
/// box is its footprint); what a generator made doesn't. A selected Attachment counts,
/// at its place in the world, unless its part moves too.
pub fn selected_parts(
    world: &World,
    selection: &[InstanceId],
    selected: Option<InstanceId>,
) -> Vec<(InstanceId, Pose)> {
    gather(world, selection, selected, false)
}

/// What the Move and Rotate handles and dragging move: the
/// [`selected_parts`], and the lights and ParticleEmitters standing free
/// (not in a part) that are selected or inside a selected Model or Folder.
pub fn movable_parts(
    world: &World,
    selection: &[InstanceId],
    selected: Option<InstanceId>,
) -> Vec<(InstanceId, Pose)> {
    gather(world, selection, selected, true)
}

/// How big a free-standing light's or emitter's box is for the handles.
const FREE_POSE_SIZE: f32 = 1.0;

/// Where a light or ParticleEmitter that stands free (or a light that
/// keeps its own place on its part) is, as a pose for the handles. `None`
/// for anything else, or one sitting on its part (it moves with its part).
pub fn free_pose(world: &World, id: InstanceId) -> Option<Pose> {
    let instance = world.get(id)?;
    // A Spline's point has only a place: the handles move it, and turn or
    // spread several of them round their middle.
    if instance.class() == ClassName::SplinePoint {
        let at = instance.property("Position")?.as_vector3()?;
        return Some(Pose {
            position: Vec3::new(at.x, at.y, at.z),
            rotation: Quat::IDENTITY,
            size: Vec3::splat(FREE_POSE_SIZE),
        });
    }
    if !instance.class().can_stand_free() {
        return None;
    }
    let (position, rotation) = axcenity_scene::mount_of(world, instance)?.own_pose()?;
    Some(Pose {
        position,
        rotation,
        size: Vec3::splat(FREE_POSE_SIZE),
    })
}

/// Whether the Scene view draws the editor's icons for lights, cameras
/// and emitters: while editing (`tool`), and not while it shows the game's
/// camera or a Sequencer shot (`game_camera`), which must look as the game
/// or the film will.
fn shows_editor_icons(tool: bool, game_camera: bool) -> bool {
    tool && !game_camera
}

/// Whether the light `id` shows its icon. A train's or a station's own
/// lamps (made by a Train, TransitLine or Station) don't, unless that
/// train or station, or something in it, is selected: dozens of them
/// covered the train and the line's stop numbers (2026-12-29 walk), and
/// the line is selected the whole time it's made, so selecting it doesn't
/// show them.
fn light_icon_shown(world: &World, selection: &[InstanceId], id: InstanceId) -> bool {
    let Some((maker, owner)) = transit_lamp_owner(world, id) else {
        return true;
    };
    let class = world.get(maker).map(|m| m.class());
    if owner == maker && class == Some(ClassName::TransitLine) {
        // A line's lamp in no train of its own: only the lamp itself.
        return selection.contains(&id);
    }
    selection
        .iter()
        .any(|&picked| picked == owner || picked == id || world.is_descendant_of(picked, owner))
}

/// What made the light `id`, and what it's part of, when it's a train's
/// or a station's own lamp (made by a Train, TransitLine or Station): its
/// train (the Model nearest above it, below what made it), else what made
/// it. `None` for any other light.
fn transit_lamp_owner(world: &World, id: InstanceId) -> Option<(InstanceId, InstanceId)> {
    let maker = axcenity_core::spline::generator_of(world, id)?;
    let class = world.get(maker).map(|m| m.class());
    if !matches!(
        class,
        Some(ClassName::Train | ClassName::TransitLine | ClassName::Station)
    ) {
        return None;
    }
    let mut owner = maker;
    let mut at = world.get(id).and_then(|i| i.parent());
    while let Some(current) = at.filter(|&c| c != maker) {
        if world
            .get(current)
            .is_some_and(|i| i.class() == ClassName::Model)
        {
            owner = current;
            break;
        }
        at = world.get(current).and_then(|i| i.parent());
    }
    Some((maker, owner))
}

/// A selected train's lamps (or a station's) crowd into a row when it's
/// seen from afar: sixteen icons along it hid the train (2026-12-30 walk).
/// Until the camera is close enough for its icons to stand apart, each
/// train shows one icon, the lamp nearest the middle of them; a lamp of
/// it selected shows them all. Other lights are kept as they are.
fn one_icon_per_far_train<T: Clone>(
    world: &World,
    selection: &[InstanceId],
    icons: Vec<(T, InstanceId, egui::Pos2)>,
) -> Vec<T> {
    let mut groups: Vec<(InstanceId, Vec<usize>)> = Vec::new();
    for (k, (_, id, _)) in icons.iter().enumerate() {
        if let Some((_, owner)) = transit_lamp_owner(world, *id) {
            match groups.iter_mut().find(|(o, _)| *o == owner) {
                Some((_, members)) => members.push(k),
                None => groups.push((owner, vec![k])),
            }
        }
    }
    let mut dropped = vec![false; icons.len()];
    for (_, members) in &groups {
        if members.len() < 2 || members.iter().any(|&k| selection.contains(&icons[k].1)) {
            continue;
        }
        let crowded = members.iter().enumerate().any(|(i, &a)| {
            members[i + 1..]
                .iter()
                .any(|&b| icons[a].2.distance(icons[b].2) < LIGHT_ICON_RADIUS * 2.0)
        });
        if !crowded {
            continue;
        }
        let middle = members
            .iter()
            .fold(egui::Vec2::ZERO, |sum, &k| sum + icons[k].2.to_vec2())
            / members.len() as f32;
        let middle = middle.to_pos2();
        let kept = members
            .iter()
            .copied()
            .min_by(|&a, &b| {
                let da = icons[a].2.distance(middle);
                let db = icons[b].2.distance(middle);
                da.total_cmp(&db)
            })
            .unwrap_or(members[0]);
        for &k in members {
            dropped[k] = k != kept;
        }
    }
    icons
        .into_iter()
        .zip(dropped)
        .filter(|(_, dropped)| !dropped)
        .map(|((icon, ..), _)| icon)
        .collect()
}

/// Keeps a drag from resizing free-standing lights and emitters: they have
/// no Size. Those left with nothing to change are dropped.
pub fn drop_free_sizes(world: &World, parts: &mut PartValues) {
    parts.retain_mut(|(id, values)| {
        if free_pose(world, *id).is_none() {
            return true;
        }
        let point = world.get(*id).map(|i| i.class()) == Some(ClassName::SplinePoint);
        values.retain(|(name, _)| *name != "Size" && !(point && *name == "Orientation"));
        !values.is_empty()
    });
}

fn gather(
    world: &World,
    selection: &[InstanceId],
    selected: Option<InstanceId>,
    free: bool,
) -> Vec<(InstanceId, Pose)> {
    let mut ids: Vec<InstanceId> = selection.to_vec();
    if let Some(selected) = selected {
        ids.retain(|id| *id != selected);
        ids.push(selected);
    }
    let mut parts: Vec<(InstanceId, Pose)> = Vec::new();
    for id in ids {
        // Selected in the Explorer, a locked thing still can't be changed.
        if world.is_locked(id) {
            continue;
        }
        // A selected Attachment moves in the world, by its offset on its part.
        if let Some(pose) = crate::constraints::tool_pose(world, id) {
            parts.retain(|(seen, _)| *seen != id);
            parts.push((id, pose));
            continue;
        }
        // A road (TerrainPath) moves by its Spline's points, as the Spline
        // does: its handles move, turn and spread the whole road.
        let id = crate::splines::spline_of_road(world, id).unwrap_or(id);
        let inside = std::iter::once(id).chain(world.descendants(id));
        for part in inside {
            // What a generator made follows the generator (a building's
            // box moves, and it's made again there). The parts a grouped
            // MeshPart keeps stay where they were grouped: Ungroup Mesh
            // moves them by how the MeshPart has moved since.
            if world.is_locked(part)
                || axcenity_core::spline::is_generated(world, part)
                || axcenity_core::csg::in_group(world, part)
            {
                continue;
            }
            let pose = world
                .get(part)
                .and_then(Pose::of)
                .or_else(|| free.then(|| free_pose(world, part)).flatten());
            let Some(pose) = pose else {
                continue;
            };
            // Seen again: it goes to the end, so the last selected stays last.
            parts.retain(|(seen, _)| *seen != part);
            parts.push((part, pose));
        }
    }
    // An Attachment on a part that moves follows it already.
    let ids: Vec<InstanceId> = parts.iter().map(|(id, _)| *id).collect();
    parts.retain(|(id, _)| !crate::constraints::on_one_of(world, *id, &ids));
    parts
}

/// The UI as laid out this frame, and the selected element's handles.
struct UiScene<'a> {
    layout: &'a UiLayout,
    handles: Option<&'a Handles>,
    /// Where the viewport's top left is, in points, and the points-to-pixels
    /// scale, to turn the mouse position into the layout's pixels.
    origin: egui::Pos2,
    pixels_per_point: f32,
    /// The screen the UI was laid out into, in physical pixels. Drags snap
    /// to its edges and center.
    viewport: UiRect,
}

impl UiScene<'_> {
    /// The topmost UI element at `pointer` (in points).
    fn hit(&self, pointer: egui::Pos2) -> Option<InstanceId> {
        let pixels = (pointer - self.origin) * self.pixels_per_point;
        self.layout.hit(pixels.x, pixels.y)
    }
}

/// What dragging did this frame, before anything is drawn.
#[derive(Default)]
struct DragInput {
    /// The handles to draw, and which one to highlight.
    shapes: Vec<gizmo::Shape>,
    highlighted: Option<Handle>,
    /// Pivot indicator to paint over the viewport: `(world_pivot, editing)`.
    pivot_indicator: Option<(Pose, bool)>,
    /// The selected UI element's handle under the mouse or being dragged.
    ui_highlighted: Option<Grip>,
    /// True if the left button is (or just was) dragging something, so the
    /// click that ends it doesn't also select something.
    in_use: bool,
    /// A part grabbed by its body this frame, to select.
    grabbed: Option<InstanceId>,
    /// A Station's platforms grabbed this frame: it's moved along a track
    /// as its card's Move does (`app/transit_station_card.rs`), not
    /// carried off as a part.
    station: Option<InstanceId>,
    edit: Option<DragEdit>,
    ui_edit: Option<UiDragEdit>,
    released: bool,
    /// Ctrl was held as a move was let go: a copy goes where it was
    /// moved, and the original goes back.
    copy: bool,
    /// Escape stopped the drag: what it moved goes back.
    cancelled: bool,
}

/// The left button as [`Viewport::track_left_press`] sees it this frame.
#[derive(Clone, Copy, Debug)]
struct LeftPress {
    /// The left button went down over the view and is the only one held,
    /// so a drag may grab what's under the mouse.
    only_left: bool,
    /// Escape was pressed: a drag under way is cancelled.
    cancel: bool,
    /// The editor's window has the focus.
    focused: bool,
}

pub struct Viewport {
    camera: FlyCamera,
    /// The Camera the view looks through (Look through), and its field of
    /// view: the editing camera draws with that lens, and the Camera's own
    /// icon isn't drawn. The app keeps the two cameras in step.
    looking_through: Option<(InstanceId, f32)>,
    /// Straight verticals (the viewport bar's button): the editing camera is
    /// drawn level with its lens shifted, so upright lines stay upright
    /// (two-point perspective, [`axcenity_render::Camera::straight_verticals`]).
    /// Never the game's camera during Play. Not saved between runs.
    pub straight_verticals: bool,
    /// The Sketch view's paper (the viewport bar's paper menu; the app
    /// saves the choice).
    pub sketch_paper: paper::Paper,
    keys: MoveKeys,
    /// True while right-dragging, when the cursor is hidden and held.
    looking: bool,
    /// Made on the first frame, once eframe has set up the GPU.
    target: Option<Target>,
    /// The renderer being made on a thread while a project opens (see
    /// [`Self::make_renderer_in_background`]). Never waited on: each frame
    /// looks whether it has come ([`Self::renderer_on_its_way`]).
    making: Option<std::sync::mpsc::Receiver<TextureRenderer>>,
    /// The renderer that thread made, until a frame draws with it.
    made: Option<TextureRenderer>,
    /// While a project opens behind the loading screen: every mesh and
    /// texture in its world is sent to the GPU, not only what's in view
    /// (see `app/session.rs`).
    pub opening: bool,
    /// When the flying speed last changed (egui's clock, in seconds), to
    /// show and fade the speed pop-up.
    speed_changed_at: Option<f64>,
    /// What's being dragged, if anything.
    drag: Option<Dragging>,
    /// The left button went down over the view (a press egui reported) and
    /// nothing has ended it since: see [`Self::track_left_press`].
    left_press: bool,
    /// A number typed over the drag under way, and the drag let go last,
    /// for exact moves, sizes and turns (`exact.rs`).
    pub exact: exact::ExactEntry,
    /// The ParticleEmitters' particles, shown while editing and during Play.
    particles: Particles,
    /// True from the left button going down with a terrain brush until
    /// it's let go.
    terrain_stroke: bool,
    /// The selected Fracture's pieces and connections (AP3d), kept while
    /// its part doesn't change.
    fracture_view: std::collections::BTreeMap<InstanceId, crate::fracture_view::FractureView>,
    /// The left button went down over the viewport for a plugin and is held.
    plugin_press: bool,
    /// Terrains' chunk meshes and weights, kept between frames, and the
    /// Terrain Studio's previews and views.
    pub terrain: TerrainCache,
    /// Mouse look, in pixels, saved for the next character step while a
    /// character controller owns the camera.
    character_look: (f32, f32),
    /// Mouse wheel notches, toward the screen positive, saved for the next
    /// character step: a third-person camera zooms by them.
    character_zoom: f32,
    /// The UI's hover and press states, transitions and tooltips over time.
    ui: axcenity_ui::UiInteraction,
    /// The UI took the last press (a widget, a scroll bar, an open
    /// Dropdown's list), so letting it go clicks no button or text box.
    ui_took_press: bool,
    /// The left button held during Play went down on the game's UI, so
    /// its release is the UI's too.
    ui_mouse_taken: bool,
    /// The screen UI's pointer while the game plays in a VR headset
    /// (`viewport/headset.rs`).
    headset_pointer: headset::HeadsetPointer,
    /// `UserInputService.MouseBehavior` and `MouseIconEnabled` as last
    /// applied to the cursor during Play.
    held_cursor: (axcenity_core::MouseBehavior, bool),
    /// The OS window `held_cursor` was asked of (`hold_cursor`).
    cursor_window: egui::ViewportId,
    /// Where the viewport was last drawn, in points.
    last_rect: egui::Rect,
    /// A Floor Plan or Sketch drawing tool was picked (not Select) while
    /// one was edited, when the viewport was last drawn: Escape puts it
    /// down before it clears the selection ([`Self::tool_armed`]).
    tool_armed: bool,
    /// Its size in pixels when last drawn, as the game's UI is laid out.
    last_pixels: (u32, u32),
    /// Where the camera was when the culling overlay went on: culling
    /// stays there until it goes off.
    frozen_culling: Option<axcenity_render::Camera>,
    /// The Streaming overlay's split of the world (roadmap R16).
    streaming_overlay: streaming_overlay::StreamingOverlay,
    /// The Acoustics view's rooms and loudness map.
    acoustics_view: acoustics_view::AcousticsView,
    /// What a click goes through for the data layers: hidden or locked
    /// ones (R16.2; hidden ones aren't drawn either, through
    /// `Streaming::set_also_hidden`).
    layer_unpickable: std::collections::HashSet<InstanceId>,
    /// How the view is cut open, as the app last gave it
    /// ([`ViewportScene::section`]): clicks pick only what's kept.
    section: Option<section::SectionCut>,
    /// Each model's own box, for leaving out what a section cuts away.
    section_boxes: section::MeshBoxes,
    /// How renovation phases are shown (Model ▸ Measure ▸ Phases), and
    /// what that view needs from the world (`crate::phases`). The app
    /// keeps the marks up to date (`EditorApp::update_layer_sets`).
    pub phase_view: crate::phases::PhaseView,
    pub phase_marks: crate::phases::PhaseMarks,
    /// The Overdraw view's numbers, once its legend's Measure was clicked;
    /// cleared when the view changes.
    overdraw: Option<axcenity_render::OverdrawStats>,
    /// Measure was clicked: the next frame drawn is read back.
    measure_overdraw: bool,
    /// The ray tracing badge's Restart now was clicked; the app restarts
    /// the editor (`take_restart_request`).
    restart_requested: bool,
    /// The ray tracing badge's Compare is on: the view is drawn without its
    /// ray traced effects, to see what they add.
    rays_hidden: bool,
    /// The LOD inspector's preview: this item (`scene::item_id`) drawn at
    /// this level whatever its size. Only what's drawn changes.
    pub lod_preview: Option<(u64, usize)>,
    /// A road being reshaped by dragging one of its points, drawn blue,
    /// or red with why it can't be built (`road::Reshaping`). The app sets
    /// it while the drag lasts.
    pub road_reshaping: Option<road::Reshaping>,
    /// The roads being made on threads of their own, outlined where
    /// they're going till they're made (`app/road_laying.rs`).
    pub roads_being_made: Vec<road::BeingMade>,
    /// The selected stretches of the Spline being edited, each by the point
    /// it starts at: drawn picked out, with the segment bar by the last.
    /// The app sets it.
    pub spline_segments: Vec<InstanceId>,
    /// The camera swinging round after a click on the view cube.
    swing: Option<view_cube::Swing>,
    /// Where the camera swings to from the next frame ([`Viewport::swing_to`]).
    swing_next: Option<FlyCamera>,
    /// The measuring grid's printed distances.
    grid_labels: grid::Labels,
    grid_glow: grid::NearbyGlow,
    /// A Spline point being dragged.
    spline_drag: Option<SplineDrag>,
    /// The left button went down on a Spline's curve and is held, so it
    /// neither selects nor drags anything else.
    spline_press: bool,
    /// A plugin's handle being dragged.
    handle_drag: Option<plugin_handles::HandleDrag>,
    /// The selected light's handle being dragged, and the one under the
    /// mouse (`light_handles.rs`).
    light_handle_drag: Option<light_handles::LightHandleDrag>,
    light_handle_hover: Option<light_handles::LightHandle>,
    /// The hovered handle's number, where it was drawn last frame (a click
    /// on it types it), and the one being typed.
    light_handle_label: Option<(light_handles::LightHandle, egui::Rect)>,
    light_handle_typing: Option<light_handles::LightTyping>,
    /// Where a right click on the Scene view asked the selected spot or
    /// rect light to point, while its menu is open.
    light_aim_at: Option<LightAim>,
    /// The terrain and spot a right click on grass opened its menu at.
    grass_menu_at: Option<(InstanceId, Vec3)>,
    /// Where the grass menu's spot was on the screen when it opened.
    grass_menu_seen: Option<egui::Pos2>,
    /// The Floor Plan tools: the tool picked, its grid, what's being drawn.
    pub plan: floor_plan::PlanInput,
    /// What a click with the tool in use would make, see-through, as the
    /// app last worked it out (`ghost`, `app/plan_ghost.rs`).
    pub ghost: ghost::GhostCache,
    /// The road the Draw Road tool would lay, or the road whose point is
    /// dragged, as a ghost at its real height (`app/road_ghost.rs`): kept
    /// apart from [`Self::ghost`], which the other tools clear each frame.
    pub road_ghost: ghost::GhostCache,
    /// The ghosts whose meshes were last sent to the GPU at once (their
    /// keys), so a ghost made again is sent in the frame that shows it.
    ghosts_sent: [Option<u64>; 2],
    /// The ray under the mouse while it's over the Scene view (last
    /// frame), for inserting where the mouse is (`spawn_spot_under_mouse`).
    pub pointer_ray: Option<axcenity_scene::Ray>,
    /// The floor a house is opened to while placing inside it
    /// (`app/inside_cutaway.rs`), said by the pointer.
    pub inside_floor: Option<String>,
    /// A light has been placed since the Lighting tool was picked up: its
    /// "Click to place" label is no longer shown.
    pub light_placed: bool,
    /// Drawings laid under floor plans to trace over, as the app last
    /// worked them out (`app/floor_plan_underlay.rs`).
    pub underlays: underlay::Shown,
    /// Last frame's buttons along the Spline being edited, by the point
    /// each stretch starts at, and the Move, Resize or Turn handles
    /// shown: what a test presses.
    pub(crate) stretch_buttons: Vec<(InstanceId, egui::Pos2)>,
    /// Each of those buttons as drawn: its stretch, its icon and where.
    pub(crate) stretch_button_rects: Vec<(InstanceId, &'static str, egui::Rect)>,
    pub(crate) handle_shapes: Vec<gizmo::Shape>,
    /// The Sketch tools: the tool picked, its grid, what's being drawn.
    pub sketch: sketch::SketchInput,
    /// The Pull tool: the face under the mouse or being pulled, a typed
    /// distance.
    pub pull: pull::PullInput,
    /// The Offset tool and Sweep Around: the face under the mouse, an
    /// outline being offset.
    pub face_tool: face_tool::FaceToolInput,
    /// The Guide and Angle Guide tools: what the mouse can take, a guide
    /// being placed.
    pub guide_tool: guide_tool::GuideToolInput,
    /// The Draw Road tool: the road being drawn.
    pub road_tool: road::RoadToolInput,
    /// The up and down handle on the selected road point, set by the app
    /// each frame (`app/road_ground.rs`).
    pub lift_handle: Option<road::LiftHandle>,
    /// Where a road end being dragged could join another road (that
    /// road's ends), set by the app each frame (`app/road_join_drag.rs`):
    /// rings show there, and the point snaps onto one near the mouse.
    pub road_join_ends: Vec<Vec3>,
    /// The outline of the junction picked (`app/intersections.rs`), drawn
    /// in the selection's blue.
    pub junction_outline: Vec<Vec3>,
    /// The selected road's lines: a drag of a picked stretch's end.
    pub lane_lines: lane_lines::LaneState,
    /// The Utility line tool: the road side pointed at, the drag's roads.
    pub utility_line: utility_line::UtilityLineInput,
    /// A transit line's Add stops: the station or track pointed at.
    pub line_tool: line_tool::LineToolInput,
    /// Insert ▸ Station being placed: its platforms' ghost at the
    /// pointer and what a click does (`app/station_place.rs`).
    pub station_place: Option<line_tool::StationGhost>,
    /// A selection box being dragged (Ctrl+Alt+left-drag, or a plain drag
    /// from empty space with the Select tool).
    box_drag: Option<box_select::BoxDrag>,
    /// What the box being dragged would pick, lit up.
    box_preview: Option<box_select::BoxPreview>,
    /// Something else (a handle, a spline point, a floor plan or sketch
    /// tool) took the left button when it went down, so dragging on from
    /// there isn't a box.
    box_press_taken: bool,
    /// The selected plant a drag started on, while the selected plants are
    /// dragged, and where on the ground the mouse last was.
    /// The plant a drag has, and where on the ground it was grabbed.
    plant_grab: Option<(PlantRef, Option<Vec3>)>,
    plant_last: Option<Vec3>,
    /// Where a drag of the selected tree line pieces started, and where it
    /// last was, on the level of the grabbed one's base.
    piece_grab: Option<(Vec3, Vec3)>,
    /// The left button went down over the view (a press egui reported) and
    /// nothing has ended it since, as [`Self::left_press`] for grabbing:
    /// only such a press starts a plain box, never a left button egui
    /// thinks is still down because its let-go was lost.
    box_left_press: bool,
    /// The Scene View bar's Box Select: with the Select tool, any plain
    /// drag draws a box, even one that starts on a part.
    pub box_mode: bool,
    /// What a selection box picks up (`box_filter.rs`).
    pub box_filter: box_filter::BoxFilter,
    /// A box also finds the ground it reaches, for the Terrain Studio's
    /// Remove an area to take the grass there away.
    pub box_grass: bool,
}

/// The texture the scene is drawn into, and egui's name for it.
struct Target {
    renderer: TextureRenderer,
    texture_id: egui::TextureId,
}

impl Viewport {
    /// Whether the ray tracing badge's Restart now was clicked since last
    /// asked.
    pub fn take_restart_request(&mut self) -> bool {
        std::mem::take(&mut self.restart_requested)
    }

    /// The graphics values the viewport draws with, once it has drawn
    /// (the Performance Advisor reads its memory budgets).
    pub fn graphics(&self) -> Option<&axcenity_render::EffectiveGraphics> {
        self.target
            .as_ref()
            .map(|target| target.renderer.graphics())
    }

    /// The last frame the viewport drew, as RGBA rows, once it has drawn.
    #[cfg(test)]
    pub fn pixels(&self) -> Option<Vec<u8>> {
        self.target
            .as_ref()
            .map(|target| target.renderer.read_pixels())
    }

    /// How many items' bounds the culling overlay holds (none while
    /// culling isn't held).
    #[cfg(test)]
    pub fn culling_bounds_held(&self) -> usize {
        self.target
            .as_ref()
            .map_or(0, |target| target.renderer.culling_bounds().len())
    }

    /// Starts making the viewport's renderer on a thread, if it isn't made
    /// yet: setting up its pipelines takes a second or more on some cards,
    /// which would otherwise freeze the first frame that draws the scene.
    /// Called while a project loads, so it's ready when the project opens.
    /// `graphics` are the settings it will draw with: set here, on the
    /// thread too, since a different anti-aliasing would make the first
    /// frame build every pipeline again (as long as making them did).
    pub fn make_renderer_in_background(
        &mut self,
        render_state: &RenderState,
        graphics: &axcenity_render::GraphicsSettings,
    ) {
        if self.target.is_some() || self.making.is_some() || self.made.is_some() {
            return;
        }
        let (sender, receiver) = std::sync::mpsc::channel();
        let device = render_state.device.clone();
        let queue = render_state.queue.clone();
        let graphics = if self.rays_hidden {
            graphics.without_ray_traced_effects()
        } else {
            graphics.clone()
        };
        // The size is a stand-in: the first frame resizes it to the panel.
        let spawned = std::thread::Builder::new()
            .name("viewport renderer".to_owned())
            .spawn(move || {
                // Made with its settings from the start, so its pipelines
                // are built once, not again by a `set_graphics`.
                let mut renderer =
                    TextureRenderer::with_graphics(&device, &queue, (640, 360), graphics);
                // The pipelines that light standard materials too, so the
                // first frame doesn't build them; other kinds are built in
                // the background as they first appear.
                renderer.prepare_pipelines();
                let _ = sender.send(renderer);
            });
        if spawned.is_ok() {
            self.making = Some(receiver);
        }
    }

    /// Lets go of the viewport's renderer, with everything of the scene
    /// it holds on the GPU: while the game is played in a VR headset the
    /// Scene View draws nothing, and the headset's own renderer holds the
    /// scene too. The next frame that draws the scene makes it again.
    pub fn release_renderer(&mut self, render_state: &RenderState) {
        self.making = None;
        self.made = None;
        if let Some(target) = self.target.take() {
            render_state
                .renderer
                .write()
                .free_texture(&target.texture_id);
        }
    }

    /// Whether the renderer is still being made on its thread. Setting up
    /// its pipelines can take many seconds (a first run, or a new driver,
    /// with nothing in the pipeline cache): the window keeps drawing the
    /// loading screen meanwhile, rather than freezing on a blank window
    /// (Linux then offers to force quit it). Looks whether it has come.
    pub fn renderer_on_its_way(&mut self) -> bool {
        let Some(receiver) = &self.making else {
            return false;
        };
        match receiver.try_recv() {
            Ok(renderer) => {
                self.made = Some(renderer);
                self.making = None;
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            // The thread failed: the first frame that draws makes one.
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.making = None;
                false
            }
        }
    }

    /// A renderer on its way from a thread that hasn't sent it yet; it
    /// fails when the returned sender is dropped unsent. For tests that
    /// need no GPU.
    #[cfg(test)]
    pub fn pretend_renderer_on_its_way(&mut self) -> std::sync::mpsc::Sender<TextureRenderer> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.making = Some(receiver);
        sender
    }

    /// How many meshes and textures are still on their way to the GPU.
    pub fn pending_uploads(&self) -> usize {
        self.target
            .as_ref()
            .map_or(0, |target| target.renderer.pending_uploads())
    }

    pub fn new() -> Self {
        Self {
            camera: start_camera(),
            looking_through: None,
            straight_verticals: false,
            sketch_paper: Default::default(),
            keys: MoveKeys::default(),
            looking: false,
            target: None,
            making: None,
            made: None,
            opening: false,
            speed_changed_at: None,
            drag: None,
            left_press: false,
            exact: exact::ExactEntry::default(),
            spline_drag: None,
            spline_press: false,
            handle_drag: None,
            light_handle_drag: None,
            light_handle_hover: None,
            light_handle_label: None,
            light_handle_typing: None,
            light_aim_at: None,
            grass_menu_at: None,
            grass_menu_seen: None,
            plan: floor_plan::PlanInput::default(),
            ghost: ghost::GhostCache::default(),
            road_ghost: ghost::GhostCache::default(),
            ghosts_sent: [None; 2],
            pointer_ray: None,
            inside_floor: None,
            light_placed: false,
            underlays: underlay::Shown::default(),
            stretch_buttons: Vec::new(),
            stretch_button_rects: Vec::new(),
            handle_shapes: Vec::new(),
            sketch: sketch::SketchInput::default(),
            pull: pull::PullInput::default(),
            face_tool: face_tool::FaceToolInput::default(),
            guide_tool: guide_tool::GuideToolInput::default(),
            road_tool: road::RoadToolInput::default(),
            lift_handle: None,
            road_join_ends: Vec::new(),
            junction_outline: Vec::new(),
            lane_lines: lane_lines::LaneState::default(),
            utility_line: utility_line::UtilityLineInput::default(),
            line_tool: line_tool::LineToolInput::default(),
            station_place: None,
            box_drag: None,
            box_preview: None,
            box_press_taken: false,
            plant_grab: None,
            plant_last: None,
            piece_grab: None,
            box_left_press: false,
            box_mode: false,
            box_filter: box_filter::BoxFilter::default(),
            box_grass: false,
            // What's dragged into water while editing isn't a dive (AP1e).
            particles: {
                let mut particles = Particles::new();
                particles.set_splashes(false);
                particles
            },
            terrain_stroke: false,
            fracture_view: Default::default(),
            plugin_press: false,
            terrain: TerrainCache::new(),
            character_look: (0.0, 0.0),
            character_zoom: 0.0,
            ui: axcenity_ui::UiInteraction::default(),
            ui_took_press: false,
            ui_mouse_taken: false,
            headset_pointer: headset::HeadsetPointer::default(),
            held_cursor: (axcenity_core::MouseBehavior::Default, true),
            cursor_window: egui::ViewportId::ROOT,
            last_rect: egui::Rect::NOTHING,
            tool_armed: false,
            last_pixels: (0, 0),
            frozen_culling: None,
            streaming_overlay: Default::default(),
            acoustics_view: Default::default(),
            layer_unpickable: Default::default(),
            section: None,
            section_boxes: Default::default(),
            phase_view: Default::default(),
            phase_marks: Default::default(),
            overdraw: None,
            measure_overdraw: false,
            restart_requested: false,
            rays_hidden: false,
            lod_preview: None,
            road_reshaping: None,
            roads_being_made: Vec::new(),
            spline_segments: Vec::new(),
            swing: None,
            swing_next: None,
            grid_labels: Default::default(),
            grid_glow: Default::default(),
        }
    }

    /// Mouse look accumulated while a character controller owns the camera,
    /// and clears it. Right and down are positive.
    pub fn take_character_look(&mut self) -> (f32, f32) {
        std::mem::take(&mut self.character_look)
    }

    /// Mouse wheel notches over the viewport while a character controller
    /// owns the camera, and clears them. Toward the screen is positive.
    pub fn take_character_zoom(&mut self) -> f32 {
        std::mem::take(&mut self.character_zoom)
    }

    /// The particles and world streaming the viewport draws, for Play to
    /// swap its own in while it draws (`Session::swap_effects`).
    pub fn effects_mut(&mut self) -> (&mut Particles, &mut axcenity_scene::Streaming) {
        (&mut self.particles, &mut self.terrain.streaming)
    }

    /// Takes every particle away, for a new world (Play, Stop, another project).
    pub fn clear_particles(&mut self) {
        self.particles.clear();
    }

    /// Uses a key for the game UI's focus during Play, by the last frame's
    /// layout (see `UiInteraction::navigate`).
    pub fn navigate_ui(
        &mut self,
        world: &World,
        key: axcenity_ui::NavKey,
    ) -> axcenity_ui::UiNavigated {
        self.ui.navigate(world, key)
    }

    /// Holds the cursor during Play as `UserInputService.MouseBehavior`
    /// asks (`mouse`, with `MouseIconEnabled`): hidden in the middle of the
    /// viewport for LockCenter, hidden where it is for
    /// LockCurrentPosition. Stop passes the defaults, which let it go.
    /// `window` is the OS window the game shows in: the editor's
    /// (`ViewportId::ROOT`) or the game's own (Play in a window).
    pub fn hold_cursor(
        &mut self,
        ctx: &egui::Context,
        mouse: (axcenity_core::MouseBehavior, bool),
        window: egui::ViewportId,
    ) {
        use axcenity_core::MouseBehavior;
        let (behavior, icon) = mouse;
        // A game that moved to another window holds the cursor there.
        if mouse != self.held_cursor || window != self.cursor_window {
            if window != self.cursor_window && self.held_cursor.0 != MouseBehavior::Default {
                capture_mouse_in(ctx, self.cursor_window, false);
            }
            self.held_cursor = mouse;
            self.cursor_window = window;
            if !self.looking {
                capture_mouse_in(ctx, window, behavior != MouseBehavior::Default);
                ctx.send_viewport_cmd_to(
                    window,
                    egui::ViewportCommand::CursorVisible(
                        icon && behavior == MouseBehavior::Default,
                    ),
                );
            }
        }
        // `Confined` (Windows, X11) lets the cursor drift; put it back.
        if behavior == MouseBehavior::LockCenter && self.last_rect.is_positive() {
            ctx.send_viewport_cmd_to(
                window,
                egui::ViewportCommand::CursorPosition(self.last_rect.center()),
            );
        }
    }

    /// The game UI's hover, press and focus states.
    pub fn ui(&self) -> &axcenity_ui::UiInteraction {
        &self.ui
    }

    /// Whether `key` is for the game UI's focus rather than the game.
    pub fn ui_takes(&self, world: &World, key: axcenity_ui::NavKey) -> bool {
        self.ui.takes(world, key)
    }

    /// The element the game UI's focus is on.
    #[cfg(test)]
    pub fn ui_selected(&self) -> Option<InstanceId> {
        self.ui.selected()
    }

    /// Lays the UI out as drawing does, without a GPU, for tests.
    #[cfg(test)]
    pub fn lay_out_ui(
        &mut self,
        world: &World,
        stylesheets: &[axcenity_ui::Stylesheet],
        size: (u32, u32),
    ) {
        let input = axcenity_ui::UiInput::default();
        let _ = self.ui.layout(world, size, stylesheets, input, None, 0.0);
    }

    /// Forgets the UI's hover, transitions and tooltip, as Play starts or
    /// stops: the edit world and the game's are different worlds.
    pub fn clear_ui(&mut self) {
        self.ui = axcenity_ui::UiInteraction::default();
    }

    /// The flying speed, in units a second.
    pub fn camera_speed(&self) -> f32 {
        self.camera.speed()
    }

    /// Sets the flying speed (kept between the camera's limits).
    pub fn set_camera_speed(&mut self, speed: f32) {
        self.camera.set_speed(speed);
    }

    /// Puts the camera back where it starts, for a newly opened project.
    /// The flying speed is a preference, not part of the project, so it stays.
    pub fn reset_camera(&mut self) {
        let speed = self.camera.speed();
        self.camera = start_camera();
        self.camera.set_speed(speed);
        self.swing = None;
        self.drag = None;
        self.particles.clear();
    }

    /// The camera's focus point, where new parts are inserted.
    /// The level of detail the item with this `scene::item_id` was last
    /// drawn at, if its mesh has levels and it was drawn lately.
    pub fn lod_level_of(&self, id: u64) -> Option<usize> {
        self.target.as_ref()?.renderer.lod_level_of(id)
    }

    /// The exposure auto exposure has settled on in the Scene View now, as
    /// a multiplier; `None` before it has drawn or with auto exposure off.
    pub fn auto_exposure_now(&self) -> Option<f32> {
        self.target.as_ref()?.renderer.auto_exposure_now()
    }

    /// The editing camera, as the renderer takes it: with the lens of the
    /// Camera it looks through, if it does.
    pub fn render_camera(&self) -> axcenity_render::Camera {
        let mut camera = self.camera.to_render_camera();
        if let Some((_, field_of_view)) = self.looking_through {
            camera.fov_y_degrees = field_of_view;
        }
        camera
    }

    /// `camera` as the Scene view draws and picks through it in a view
    /// `aspect` wide: with straight verticals on, levelled with its lens
    /// shifted; else as it is.
    pub fn straight_view(
        &self,
        camera: axcenity_render::Camera,
        aspect: f32,
    ) -> (axcenity_render::Camera, axcenity_render::View) {
        match self
            .straight_verticals
            .then(|| camera.straight_verticals(aspect))
            .flatten()
        {
            Some((camera, projection)) => (
                camera,
                axcenity_render::View {
                    projection,
                    ..Default::default()
                },
            ),
            None => (camera, axcenity_render::View::default()),
        }
    }

    /// The editing camera as the Scene view in `rect` draws it
    /// ([`Self::straight_view`] of [`Self::render_camera`]).
    pub fn editing_view(
        &self,
        rect: egui::Rect,
    ) -> (axcenity_render::Camera, axcenity_render::View) {
        self.straight_view(self.render_camera(), rect.width() / rect.height().max(1.0))
    }

    /// Where the Scene view was last drawn, in points (hand tests that
    /// click in it).
    #[cfg(test)]
    pub fn last_rect(&self) -> egui::Rect {
        self.last_rect
    }

    /// Screen points of the editing camera in `rect`, as drawn.
    #[cfg(test)]
    pub fn editing_screen(&self, rect: egui::Rect) -> Screen {
        let (camera, view) = self.editing_view(rect);
        Screen::with_view(camera, view, rect)
    }

    /// Looks through a Camera (its id and field of view), or stops.
    pub fn set_looking_through(&mut self, camera: Option<(InstanceId, f32)>) {
        self.looking_through = camera;
    }

    /// The Camera the view looks through, if any.
    pub fn looking_through(&self) -> Option<InstanceId> {
        self.looking_through.map(|(id, _)| id)
    }

    pub fn focus(&self) -> Vec3 {
        self.camera.focus()
    }

    /// Where a new part goes in `world`: in front of the camera, on what
    /// the middle of the view looks at (`spawning::spot`).
    pub fn spawn_spot(&self, world: &axcenity_core::World) -> crate::spawning::Spot {
        let camera = self.render_camera();
        let (width, height) = self.pixel_size();
        // Before the first frame there's no size yet: a common screen shape.
        let aspect = if width > 0 && height > 0 {
            width as f32 / height as f32
        } else {
            16.0 / 9.0
        };
        let view = axcenity_scene::CameraView::new(camera, aspect);
        crate::spawning::spot(
            world,
            camera.position,
            camera.look_at - camera.position,
            Some(&view),
        )
    }

    /// The spot on the ground under the mouse, while it's over the Scene
    /// view (a shortcut or the command palette used there); `None` with
    /// the mouse elsewhere (a menu, the ribbon), or over nothing to stand
    /// on, which inserts in front of the camera instead.
    pub fn spawn_spot_under_mouse(
        &self,
        world: &axcenity_core::World,
    ) -> Option<crate::spawning::Spot> {
        let ray = self.pointer_ray?;
        let hit = axcenity_scene::pick_hit(world, ray, None)?;
        (hit.normal.y >= 0.5).then(|| crate::spawning::Spot {
            point: ray.at(hit.distance),
            normal: hit.normal,
            floating: false,
        })
    }

    /// Where the camera is and which way it looks (degrees, like a Part's
    /// Orientation), for `workspace.CurrentCamera` during Play.
    pub fn camera_view(&self) -> (axcenity_core::Vector3, axcenity_core::Vector3) {
        self.camera.view()
    }

    /// Sets the size the viewport was last drawn at, for tests that don't draw.
    #[cfg(test)]
    pub fn set_pixel_size(&mut self, size: (u32, u32)) {
        self.last_pixels = size;
    }

    /// The viewport's size in pixels when last drawn: the game's view, for
    /// `Camera.ViewportSize` and screen points.
    pub fn pixel_size(&self) -> (u32, u32) {
        self.last_pixels
    }

    /// Moves the camera where a LocalScript put it during Play.
    pub fn set_camera_view(
        &mut self,
        position: axcenity_core::Vector3,
        orientation: axcenity_core::Vector3,
    ) {
        self.swing = None;
        self.camera.set_view(position, orientation);
    }

    /// Points the camera at `target` from `position` (following a Team
    /// Create member's camera, and tests).
    pub fn look_at(&mut self, position: Vec3, target: Vec3) {
        self.swing = None;
        self.swing_next = None;
        self.camera = FlyCamera::looking_at(position, target);
    }

    /// Swings the camera smoothly round to `to` from the next frame (at
    /// once when motion is reduced), keeping its flying speed.
    pub fn swing_to(&mut self, to: FlyCamera) {
        self.swing_next = Some(to);
    }

    /// Where the camera is about to swing to, in tests.
    #[cfg(test)]
    pub fn swinging_to(&self) -> Option<FlyCamera> {
        self.swing_next
    }

    /// Whether `point` and the spot `height` units above it both show well
    /// inside the view (not in its outer tenth).
    pub fn shows(&self, point: Vec3, height: f32) -> bool {
        let (width, tall) = self.pixel_size();
        let aspect = if width > 0 && tall > 0 {
            width as f32 / tall as f32
        } else {
            16.0 / 9.0
        };
        let view = axcenity_scene::CameraView::new(self.render_camera(), aspect);
        [point, point + Vec3::Y * height].iter().all(|&at| {
            view.project_point(at)
                .is_some_and(|screen| screen.x.abs() <= 0.9 && screen.y.abs() <= 0.9)
        })
    }

    /// Slides the camera, without turning or zooming, so `point` is in the
    /// middle of the view when it and `height` above it don't show: a new
    /// character moved to open ground beside the view's centre stays seen.
    pub fn keep_in_view(&mut self, point: Vec3, height: f32) {
        if self.shows(point, height) {
            return;
        }
        let middle = point + Vec3::Y * (height / 2.0);
        self.swing = None;
        self.camera.position += middle - self.camera.focus();
    }

    /// The camera as it is now, to swing back to later.
    pub fn fly_camera(&self) -> FlyCamera {
        self.camera
    }

    /// Swings the camera round to look at a box around `center` reaching
    /// `radius` from it, from the way it looks now, close enough that the
    /// box fills about half the view (Explorer double-click). `now` is
    /// egui's clock; at once when `seconds` is 0 (reduced motion).
    pub fn frame(&mut self, center: Vec3, radius: f32, now: f64, seconds: f32) {
        let forward = self.camera.forward();
        let distance = (radius.max(0.5) * 2.5).max(4.0);
        let mut to = FlyCamera::looking_at(center - forward * distance, center);
        to.set_speed(self.camera.speed());
        if seconds > 0.0 {
            self.swing = Some(view_cube::Swing::new(self.camera, to, now, seconds));
        } else {
            self.swing = None;
            self.camera = to;
        }
    }

    /// What the part being moved has done so far, while one is.
    fn drag_report(&self) -> Option<&crate::snapping::points::DragReport> {
        match self.drag.as_ref()? {
            Dragging::Handle(drag) => drag.report(),
            Dragging::Pivot(drag) => drag.report(),
            Dragging::Body(place, _) => place.report.as_deref(),
            Dragging::Icon(drag, _) => drag.report.as_deref(),
            Dragging::Ui(_) => None,
        }
    }

    /// The Measurements box's reading (`exact.rs`): what a typed number
    /// means and the amount so far, and what's typed, while a move, a
    /// resize or a turn is dragged (`live`), else for the drag let go last.
    pub fn measurements(&self) -> Option<exact::Reading<'_>> {
        let typed = Some(self.exact.typed.as_str()).filter(|typed| !typed.is_empty());
        let live = |measure, amount| exact::Reading {
            measure,
            amount,
            typed,
            live: true,
        };
        match self.drag.as_ref() {
            Some(Dragging::Handle(drag)) => Some(live(drag.handle.measure(), drag.amount())),
            Some(Dragging::Body(..) | Dragging::Icon(..)) => {
                let moved = self
                    .drag_report()
                    .map_or(0.0, |report| report.moved.length());
                Some(live(gizmo::Measure::Distance, moved))
            }
            Some(_) => None,
            None => self.exact.last.as_ref().map(|last| exact::Reading {
                measure: last.redo.measure(),
                amount: last.redo.amount(),
                typed: None,
                live: false,
            }),
        }
    }

    /// What's being dragged now, for the status bar's next step.
    pub fn dragged(&self) -> Option<Dragged> {
        Some(match self.drag.as_ref()? {
            Dragging::Handle(drag) => Dragged::Handle(drag.handle),
            Dragging::Pivot(_) => Dragged::Pivot,
            Dragging::Body(..) | Dragging::Icon(..) => Dragged::Body,
            Dragging::Ui(_) => Dragged::Ui,
        })
    }

    /// Whether a Floor Plan or Sketch tool other than Select was picked
    /// (or a sketch is being drawn anywhere or placed) when the viewport
    /// was last drawn, so Escape puts that down first.
    pub fn tool_armed(&self) -> bool {
        self.tool_armed
    }

    /// True while a part or a handle is being dragged, or a terrain stroke
    /// is under way.
    pub fn is_dragging(&self) -> bool {
        self.drag.is_some() || self.terrain_stroke
    }

    /// Fills `ui` with the viewport: moves the camera from this frame's
    /// input, then draws `world` from there with a box around `selected`,
    /// and `tool`'s handles on it. Returns what a click picked and what a
    /// drag changed; the app applies those to the world. With no `tool`
    /// (during Play), nothing can be dragged.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: &RenderState,
        scene: ViewportScene<'_>,
    ) -> ViewportOutput {
        let ViewportScene {
            top_inset,
            world,
            assets,
            selected,
            selection,
            plants,
            pieces,
            tool,
            snap,
            modes,
            edit_pivot,
            preview,
            emits,
            stylesheets,
            focused_text,
            loading_screen,
            hotbar,
            ability_bar,
            quests,
            dialogue,
            leaderboard,
            chat,
            prompts,
            menu_open,
            cutscene,
            captions,
            click_cursor,
            console,
            light_cones,
            game_ui,
            game_screen_alone,
            view_cube: show_cube,
            wind_dial: show_wind_dial,
            ray_badge: show_ray_badge,
            grid: show_grid,
            move_guide,
            grid_strength,
            overlays,
            view_mode,
            debug_rays,
            nav_mesh,
            agent_paths,
            stale_light_probes,
            physics,
            poses,
            blends,
            unseen,
            headless,
            playing: game_playing,
            terrain_brush,
            terrain_ghost,
            ground_ghost,
            constraint_pick,
            measure: measuring,
            light_place,
            piece_place,
            pull: pulling,
            face_tool: face_tool_kind,
            guide_tool: guide_tool_kind,
            road_tool: road_width,
            utility_line: utility_roads,
            transit_line,
            clearances,
            section: section_cut,
            spline_editing,
            track_join,
            route,
            lane_lines,
            floor_plan,
            sketch: sketch_editing,
            plugin_mouse,
            plugin_drawings,
            plugin_handles,
            play_camera,
            graphics,
            others,
        } = scene;
        // A game is never cut open, and clicks in it go where they would.
        let section_cut = section_cut.filter(|_| !game_playing);
        self.section = section_cut;
        // A brush takes the left button: no handles, dragging or picking.
        let brush = terrain_brush.filter(|_| tool.is_some());
        // So does the Constraint tool, which picks surfaces.
        let picking = constraint_pick.filter(|_| tool.is_some());
        // And the Measure tool, which puts points.
        let measuring = measuring.filter(|_| tool.is_some());
        let picking = picking.or(measuring.map(|view| view.points.last().copied()));
        // And the Pull tool, which pulls faces.
        let pulling = pulling && tool.is_some() && !game_playing && picking.is_none();
        let picking = picking.or(pulling.then_some(None));
        // And the Offset tool or Sweep Around, which take faces.
        let face_tool_kind =
            face_tool_kind.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(face_tool_kind.map(|_| None));
        // And the guide tools.
        let guide_tool_kind =
            guide_tool_kind.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(guide_tool_kind.map(|_| None));
        // And the Draw Road tool.
        let road_width =
            road_width.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(road_width.map(|_| None));
        // And the Utility line tool.
        let utility_roads =
            utility_roads.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(utility_roads.map(|_| None));
        // And a transit line's Add stops.
        let transit_line = transit_line.filter(|_| !game_playing);
        let line_adding = transit_line
            .filter(|view| view.adding && tool.is_some() && picking.is_none());
        let picking = picking.or(line_adding.map(|_| None));
        // And the Lighting tool, which places lights.
        let light_place =
            light_place.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(light_place.map(|_| None));
        // And a piece armed in the Place panel, which places it.
        let piece_place =
            piece_place.filter(|_| tool.is_some() && !game_playing && picking.is_none());
        let picking = picking.or(piece_place.map(|_| None));
        let plugin_button = plugin_mouse == Some(true) && play_camera.is_none();
        let drag_tool = if brush.is_some() || picking.is_some() || plugin_button {
            None
        } else {
            tool
        };
        let size = ui.available_size();
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
        self.last_rect = rect;
        // A right click (released inside egui's click limits; a right
        // drag looks around and cancels nothing) while a line is drawn
        // is Escape: the line ends and what's placed stays.
        let line_drawn = self.plan.drawing()
            || self.sketch.drawing()
            || (road_width.is_some() && !self.road_tool.points.is_empty())
            || measuring.is_some_and(|view| !view.points.is_empty() && !view.done);
        if tool.is_some() && line_drawn && response.clicked_by(egui::PointerButton::Secondary) {
            ui.input_mut(|input| input.events.push(escape_press()));
        }
        // The renderer made while the project loaded isn't here yet: say
        // so with the loading screen's sliding bar (the loading screen
        // covers this while it's up), never wait for it, so the window
        // keeps answering.
        if self.target.is_none() && self.renderer_on_its_way() {
            crate::loading::paint_scene_view_wait(ui, rect, axcenity_render::pipeline_builds());
            return ViewportOutput::default();
        }
        let pixels_per_point = ui.ctx().pixels_per_point();
        // On a dense screen, built-in graphics draw fewer pixels than the
        // screen has (`GraphicsSettings::render_scale_on`).
        let graphics = &axcenity_render::GraphicsSettings {
            pixels_per_point: Some(pixels_per_point),
            ..graphics.clone()
        };
        let pointer = ui.input(|input| input.pointer.latest_pos());
        let pointer_pixels = pointer
            .filter(|_| response.contains_pointer())
            .map(|pointer| (pointer - rect.min) * pixels_per_point)
            .map(|position| [position.x, position.y]);
        // During Play, the wheel over a ScrollingFrame scrolls it (by the
        // last frame's layout) instead of moving the camera.
        let mut scrolled = Vec::new();
        let mut widget_values = Vec::new();
        let wheel_taken = match pointer_pixels.filter(|_| tool.is_none() && response.hovered()) {
            Some(at) => {
                let (smooth, raw) =
                    ui.input(|input| (input.smooth_scroll_delta, crate::wheel::raw(input)));
                if smooth == egui::Vec2::ZERO && raw == egui::Vec2::ZERO {
                    false
                } else {
                    let delta = -smooth * pixels_per_point;
                    let wheel = self.ui.wheel(world, at, [delta.x, delta.y]);
                    scrolled.extend(wheel.moved);
                    wheel.taken
                }
            }
            None => false,
        };
        let unmoved = (self.camera.position, self.camera.forward());
        self.handle_input(
            ui,
            &response,
            rect.height(),
            play_camera.is_some_and(|play| play.holds),
            wheel_taken,
        );
        if let Some(mut to) = self.swing_next.take() {
            to.set_speed(self.camera.speed());
            let seconds = if ui.ctx().global_style().animation_time > 0.0 {
                view_cube::SWING_SECONDS
            } else {
                0.0
            };
            let now = ui.input(|input| input.time);
            self.swing = Some(view_cube::Swing::new(self.camera, to, now, seconds));
        }
        // Moving the camera yourself stops a view cube swing; otherwise it
        // carries on.
        if let Some(swing) = self.swing {
            if (self.camera.position, self.camera.forward()) != unmoved {
                self.swing = None;
            } else {
                let (camera, done) = swing.at(ui.input(|input| input.time));
                self.camera = camera;
                if done {
                    self.swing = None;
                } else {
                    ui.ctx().request_repaint();
                }
            }
        }
        // The game's camera during Play; else the editing camera, through
        // straight verticals' shifted lens while they're on.
        let (camera, shown_view) = match play_camera {
            Some(play) => (play.shown.render_camera(), axcenity_render::View::default()),
            None => self.editing_view(rect),
        };
        let screen = Screen::with_view(camera, shown_view, rect);
        self.pointer_ray = pointer
            .filter(|_| response.contains_pointer() && play_camera.is_none())
            .map(|at| screen.ray(at));

        // The texture is sized in physical pixels, so it stays sharp on
        // high-DPI screens where one point is several pixels.
        let pixels = size * pixels_per_point;
        let (width, height) = (pixels.x.round() as u32, pixels.y.round() as u32);
        self.last_pixels = (width, height);
        // During Play a press on a ScrollingFrame's bar drags it, and one on
        // its content scrolls it once it has moved far enough; either way
        // the button under it doesn't fire. A press on a widget changes its
        // value instead, and one while a Dropdown's list is open picks from
        // it or closes it.
        let (primary_pressed, primary_down) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
            )
        });
        // While editing, the Scene's bar covers the top of the view, so the
        // game's Screens are laid out below it (a HUD's Menu button and coin
        // counter would hide under it), and with an element of a Screen
        // selected only that Screen is drawn.
        let covered = if game_playing { 0.0 } else { top_inset * pixels_per_point };
        self.ui.set_covered_edges([covered, 0.0, 0.0, 0.0]);
        self.ui.set_only(game_screen_alone.filter(|_| !game_playing));
        if tool.is_none()
            && game_ui
            && let Some(at) = pointer_pixels
        {
            let scroll = if primary_pressed {
                let press = self.ui.press(world, at);
                self.ui_took_press = press.taken;
                press
            } else if primary_down {
                self.ui.drag(world, at)
            } else {
                axcenity_ui::UiScrolled::default()
            };
            scrolled.extend(scroll.moved);
            widget_values.extend(scroll.value);
        }
        let scrolling = self.ui.scrolling();
        let input = axcenity_ui::UiInput {
            pointer: pointer_pixels,
            pressed: None,
            focused: focused_text,
            on_top: loading_screen,
        };
        // What a click lands on: the UI with nothing hovered. `self.ui.layout`
        // below reuses it as its first pass (M14).
        let base_layout =
            self.ui
                .hit_layout(world, (width, height), stylesheets, input, Some(&camera));
        // The game hears every click; one on its UI is `gameProcessedEvent`.
        let game_input = if tool.is_none() {
            let events = ui.input(|input| input.events.clone());
            let area = game_input::GameArea {
                rect,
                pixels_per_point,
                hovered: response.contains_pointer(),
                wheel_taken,
            };
            let took = self.ui_took_press;
            area.input(
                &events,
                |[x, y]| {
                    took || (game_ui
                        && (base_layout.hit_button(x, y).is_some()
                            || base_layout.hit_text_box(x, y).is_some()))
                },
                &mut self.ui_mouse_taken,
            )
        } else {
            Vec::new()
        };
        let held_button = (primary_down && !scrolling && game_ui)
            .then(|| pointer_pixels.and_then(|[x, y]| base_layout.hit_button(x, y)))
            .flatten();
        let seconds = ui.input(|input| input.unstable_dt).min(MAX_FRAME_SECONDS);
        let ui_layout = self.ui.layout(
            world,
            (width, height),
            stylesheets,
            axcenity_ui::UiInput {
                pressed: held_button,
                ..input
            },
            Some(&camera),
            seconds,
        );
        // Transitions and tooltips move on without input.
        if ui_layout.animating {
            ui.ctx().request_repaint();
        }
        // During Play, the UI's cursor (CSS `cursor`): a hand on buttons.
        if tool.is_none() && response.hovered() && !self.looking {
            ui.ctx().set_cursor_icon(match ui_layout.cursor {
                // Over a ClickDetector's part, its CursorIcon.
                axcenity_ui::UiCursor::Default if click_cursor.is_some() => {
                    css_cursor(click_cursor.as_deref().unwrap_or_default())
                }
                axcenity_ui::UiCursor::Default => egui::CursorIcon::Default,
                axcenity_ui::UiCursor::Pointer => egui::CursorIcon::PointingHand,
                axcenity_ui::UiCursor::Text => egui::CursorIcon::Text,
                axcenity_ui::UiCursor::NotAllowed => egui::CursorIcon::NotAllowed,
            });
        }
        let handles = selected
            .and_then(|id| ui_layout.element(id))
            .map(|&element| Handles::new(element, world, stylesheets, rect.min, pixels_per_point));
        let ui_scene = UiScene {
            layout: &ui_layout,
            handles: handles.as_ref(),
            origin: rect.min,
            pixels_per_point,
            viewport: UiRect {
                x: 0.0,
                y: 0.0,
                width: width as f32,
                height: height as f32,
            },
        };

        // Lights only show as icons while editing (there's a tool), as in
        // Unreal's editor; the game itself doesn't show them, nor does a
        // shot the Sequencer's preview looks through, which is the film.
        // The Camera looked through is where the eye is: its icon would
        // cover the view.
        let markers = if shows_editor_icons(tool.is_some(), play_camera.is_some()) {
            let mut markers = axcenity_scene::light_markers(world);
            markers.retain(|marker| Some(marker.id) != self.looking_through());
            markers.retain(|marker| light_icon_shown(world, selection, marker.id));
            markers
        } else {
            Vec::new()
        };
        // Only lights whose icon is on screen can be clicked, but a light
        // just off screen can still shine into view. Only those standing
        // free (or keeping their own place on a part) have an icon: one
        // sitting on a part is picked and moved by its part.
        let lights = markers
            .iter()
            .filter(|marker| marker.part.is_none() || marker.offset)
            .filter_map(|marker| {
                let at = screen.point(marker.position)?;
                rect.contains(at)
                    .then(|| ((marker.clone(), at), marker.id, at))
            })
            .collect::<Vec<_>>();
        let lights: Vec<(LightMarker, egui::Pos2)> =
            one_icon_per_far_train(world, selection, lights);
        // What of the view cube is under the mouse, while editing: a click
        // on it turns the camera instead of selecting what's behind it.
        let editing = play_camera.is_none() && tool.is_some();
        let cube_folded = scene_folds::is_folded(ui.ctx(), scene_folds::VIEW_CUBE);
        let cube = editing && show_cube && !cube_folded;
        let cube_hit = pointer
            .filter(|_| cube && response.hovered())
            .and_then(|at| view_cube::hit_under(rect, self.camera.forward(), at));
        if cube_hit.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        // Ctrl+Alt+left-drag draws a selection box while editing, before
        // anything else can take the press, with the Draw Road tool on too
        // (Paul 2026-12-25: a box didn't pick up roads while drawing them).
        let boxes = picking.is_none() || road_width.is_some();
        // A plain drag from empty space boxes too, with the Select tool
        // and nothing else that draws with the left button in use.
        let plain = drag_tool == Some(Tool::Select)
            && picking.is_none()
            && floor_plan.is_none()
            && sketch_editing.is_none()
            && !self.sketch.anywhere
            && !self.sketch.placing
            && !plugin_button;
        // Empty space: nothing a drag would grab where the button went
        // down (no UI element, light icon or unlocked part; the ground
        // isn't carried). Only looked at as a drag starts.
        let plant_press = if editing
            && brush.is_none()
            && picking.is_none()
            && !plugin_button
            && matches!(drag_tool, Some(Tool::Select | Tool::Move))
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            self.press_on_selected_plant(ui, world, assets, &screen, plants)
        } else {
            None
        };
        let piece_press = if editing
            && brush.is_none()
            && picking.is_none()
            && !plugin_button
            && plant_press.is_none()
            && matches!(drag_tool, Some(Tool::Select | Tool::Move))
            && response.drag_started_by(egui::PointerButton::Primary)
        {
            self.press_on_selected_piece(ui, world, &screen, pieces)
        } else {
            None
        };
        let empty = plain
            && response.drag_started_by(egui::PointerButton::Primary)
            && ui
                .input(|input| input.pointer.press_origin())
                .is_some_and(|at| {
                    ui_scene.hit(at).is_none()
                        && light_at(&lights, at).is_none_or(|id| self.unpickable(world, id))
                        && self.pick_unlocked(world, screen.ray(at)).is_none_or(|hit| {
                            world.get(hit.part).map(Instance::class) == Some(ClassName::Terrain)
                                || scatter_of(world, hit.part).is_some()
                        })
                })
            // A drag from a selected plant moves the plants instead; one
            // from a plant (or a tree line's tree) not selected boxes, so a
            // forest seen from above can be boxed.
            && plant_press.is_none()
            && piece_press.is_none();
        let (box_taken, boxed) = if editing && brush.is_none() && boxes && cube_hit.is_none() {
            self.box_select_input(
                ui, &response, &screen, world, assets, overlays, plain, empty,
            )
        } else {
            self.box_drag = None;
            self.box_preview = None;
            (false, None)
        };
        // Plugin handles take a press on them while editing, before anything else.
        let (plugin_handle, handle_taken) =
            if editing && brush.is_none() && picking.is_none() && !plugin_button && !box_taken {
                let step = snap.move_on.then_some(snap.move_step);
                self.plugin_handle_input(ui, &response, &screen, &plugin_handles, step)
            } else {
                self.handle_drag = None;
                (None, false)
            };
        // So do the selected light's handles: its reach, cone and size.
        // Shown with the Lighting tool on too, so a light just placed can be
        // pulled at once; a press on a handle doesn't place another.
        let light_handles = if editing
            && brush.is_none()
            && (picking.is_none() || light_place.is_some())
            && !plugin_button
            && !box_taken
            && !handle_taken
        {
            light_handles::selected_handles(
                world,
                &markers,
                selection,
                self.camera.forward(),
                &screen,
            )
        } else {
            Vec::new()
        };
        let (mut light_edit, light_taken) = if light_handles.is_empty() {
            self.light_handle_drag = None;
            self.light_handle_hover = None;
            self.light_handle_label = None;
            self.light_handle_typing = None;
            (None, false)
        } else {
            self.light_handle_input(ui, &response, &screen, &light_handles)
        };
        let light_busy =
            light_taken || self.light_handle_hover.is_some() || self.light_handle_typing.is_some();
        let handle_taken = handle_taken || light_taken;
        // The Floor Plan tools take the left button while a plan is edited,
        // but for a Sketch drawing tool, New Sketch or Pull, which work on
        // its walls and floors.
        let sketch_drawing = self.sketch.anywhere || self.sketch.placing || pulling;
        let (plan, plan_taken) = if editing
            && !sketch_drawing
            && brush.is_none()
            && picking.is_none()
            && !plugin_button
            && !handle_taken
            && !box_taken
        {
            self.plan.move_step = snap.move_on.then_some(snap.move_step);
            self.plan
                .input(ui, &response, &screen, world, floor_plan, selection)
        } else {
            self.plan.stop();
            (None, false)
        };
        let plan_released = self.plan.take_released();
        let handle_taken = handle_taken || plan_taken;
        // So do the Sketch tools while a sketch is edited or placed.
        let (sketch, sketch_taken) = if editing
            && brush.is_none()
            && picking.is_none()
            && !plugin_button
            && !handle_taken
            && !box_taken
        {
            self.sketch.extrude =
                sketch_editing.and_then(|sketch| sketch::shown_extrude(world, sketch, selected));
            self.sketch.sized =
                sketch_editing.and_then(|sketch| sketch::sized_profile(world, sketch, selected));
            self.sketch.shape_face = match (sketch_editing, self.sketch.extrude) {
                (Some(sketch), None) => sketch::picked_shape(world, sketch, selected)
                    .and_then(|profile| pull::shape_cap(world, sketch, profile)),
                _ => None,
            };
            self.sketch
                .input(ui, &response, &screen, world, sketch_editing, section_cut)
        } else {
            self.sketch.stop();
            (None, false)
        };
        let sketch_released = self.sketch.take_released();
        self.tool_armed = editing
            && ((floor_plan.is_some() && self.plan.tool != floor_plan::PlanTool::Select)
                || (sketch_editing.is_some() && self.sketch.tool != sketch::SketchTool::Select)
                || self.sketch.anywhere
                || self.sketch.placing);
        let handle_taken = handle_taken || sketch_taken;
        // A selected road's painted lines take a press on them, after the
        // road's own points.
        let (lane_line, lane_taken) = match &lane_lines {
            Some(view)
                if editing
                    && brush.is_none()
                    && picking.is_none()
                    && !plugin_button
                    && !handle_taken
                    && !box_taken =>
            {
                // The road's points, and the selection's Move, Resize or
                // Turn handles (as drawn last frame), come before its lines.
                let road_handle = |pointer| {
                    view.spline.is_some_and(|spline| {
                        crate::splines::hit_point(&screen, world, spline, pointer).is_some()
                    }) || gizmo::hovered(&self.handle_shapes, pointer).is_some()
                };
                self.lane_lines
                    .input(ui, &response, &screen, view, road_handle, SELECTION_COLOR)
            }
            _ => {
                self.lane_lines.clear();
                (None, false)
            }
        };
        let handle_taken = handle_taken || lane_taken;
        // Splines take a press on their curve or points while editing.
        let (spline, spline_taken, spline_released) = if editing
            && brush.is_none()
            && picking.is_none()
            && !plugin_button
            && !handle_taken
            && !box_taken
        {
            self.spline_input(ui, &response, &screen, world, spline_editing)
        } else {
            self.spline_drag = None;
            self.spline_press = false;
            (None, false, false)
        };
        // The selected plants, dragged by one of them along the ground.
        let (plant_taken, plant_drag) = if editing && brush.is_none() && !box_taken {
            self.plant_drag_input(ui, &response, &screen, world, plant_press)
        } else {
            self.plant_grab = None;
            (false, None)
        };
        // The selected tree line pieces, dragged by one of them.
        let (piece_taken, piece_drag) = if editing && brush.is_none() && !box_taken {
            self.piece_drag_input(ui, &response, &screen, piece_press)
        } else {
            self.piece_grab = None;
            (false, None)
        };
        let plant_taken = plant_taken || piece_taken;
        // Whether anything took the left button as it went down, so a drag
        // from there isn't a box.
        if ui.input(|input| input.pointer.primary_pressed()) {
            self.box_press_taken = spline_taken || handle_taken;
        }
        let drag_tool = if spline_taken || handle_taken || box_taken || plant_taken {
            None
        } else {
            drag_tool
        };
        let drag = self.drag_input(
            ui,
            &response,
            &screen,
            world,
            assets,
            DragSelection {
                selected,
                selection,
                modes,
                edit_pivot,
            },
            drag_tool,
            snap,
            &ui_scene,
            stylesheets,
            &lights,
        );
        let modifiers = ui.input(|input| input.modifiers);
        // A stroke ends with its brush: one left running (its tool put down
        // or Play started before the button came up) would keep
        // `is_dragging` true, and Insert, Delete and the rest would do
        // nothing.
        if brush.is_none() {
            self.terrain_stroke = false;
        }
        let terrain = brush.map(|brush| self.terrain_input(ui, &response, &screen, world, brush));
        let clicked = match drag.grabbed {
            Some(part) => Some(Clicked {
                part: Some(part),
                plant: None,
                scattered: None,
                modifiers,
                keep_group: selection.contains(&part),
                at: None,
            }),
            None if drag.in_use
                || brush.is_some()
                || picking.is_some()
                || plugin_button
                || spline_taken
                || handle_taken
                || box_taken
                || plant_taken
                || cube_hit.is_some() =>
            {
                None
            }
            None => self.clicked_part(ui, &response, &screen, world, assets, &ui_scene, &lights),
        };
        let playing = tool.is_none() && response.clicked_by(egui::PointerButton::Primary);
        let took_press = self.ui_took_press;
        let clicked_ui = |hit: fn(&axcenity_ui::UiLayout, f32, f32) -> Option<InstanceId>| {
            (playing && game_ui && !took_press).then(|| {
                response.interact_pointer_pos().and_then(|pointer| {
                    let position = (pointer - rect.min) * pixels_per_point;
                    hit(&ui_layout, position.x, position.y)
                })
            })
        };
        let activated = clicked_ui(axcenity_ui::UiLayout::hit_button)
            .flatten()
            .filter(|_| !scrolling)
            .filter(|&button| self.ui.activate(world, button));
        if !primary_down {
            let released = self.ui.release(world, pointer_pixels);
            widget_values.extend(released.value);
        }
        let text_box = clicked_ui(axcenity_ui::UiLayout::hit_text_box).flatten();
        let made = self.made.take();
        let target = self.target.get_or_insert_with(|| {
            // Made on a thread while the project loaded, if it was (`show`
            // draws nothing until it's come), or made here.
            let renderer = made.unwrap_or_else(|| {
                TextureRenderer::new(&render_state.device, &render_state.queue, width, height)
            });
            let texture_id = render_state.renderer.write().register_native_texture(
                &render_state.device,
                renderer.view(),
                wgpu::FilterMode::Linear,
            );
            Target {
                renderer,
                texture_id,
            }
        });
        // Does nothing unless the settings changed. While the ray tracing
        // badge's Compare is on, the effects are left out of what's drawn.
        if self.rays_hidden {
            target
                .renderer
                .set_graphics(&graphics.without_ray_traced_effects());
        } else {
            target.renderer.set_graphics(graphics);
        }
        target.renderer.set_debug_view(view_mode.debug_view());
        target.renderer.set_sketch_style(self.sketch_paper.style());
        target.renderer.set_illuminance(legend::illuminance());
        target.renderer.preview_lod(self.lod_preview);
        self.frozen_culling = (overlays.culling || view_mode.holds_culling())
            .then(|| self.frozen_culling.unwrap_or(camera));
        target.renderer.freeze_culling(self.frozen_culling);
        if target.renderer.size() != (width.max(1), height.max(1)) {
            target.renderer.resize(width, height);
            // The resize made a new texture, so point egui's name at it.
            render_state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &render_state.device,
                    target.renderer.view(),
                    wgpu::FilterMode::Linear,
                    target.texture_id,
                );
        }

        // Big emitters move on the GPU, where it runs compute shaders.
        self.particles
            .set_gpu(target.renderer.capabilities().compute_shaders);
        // During Play the game's frame moves its particles on (they're
        // swapped in for drawing: `Session::swap_effects`).
        if !game_playing {
            for &(emitter, count) in emits {
                self.particles.emit(world, emitter, count);
            }
            self.particles
                .update_against(world, seconds, &mut |skip, paths| {
                    crate::play::particle_surfaces(world, assets, skip, paths)
                });
        }
        // Particles keep moving without input, so keep drawing frames.
        if self.particles.is_active(world) {
            ui.ctx().request_repaint();
        }
        let still = axcenity_scene::Poses::new();
        let poses = poses.unwrap_or(&still);
        self.terrain.set_blends(blends.unwrap_or_default());
        self.terrain.set_unseen(world, unseen);
        self.terrain.set_headless(headless);
        // During Play the game's frame streams the world, as for particles.
        if !game_playing {
            stream_editing(
                &mut self.terrain.streaming,
                world,
                overlays.stream_editing,
                camera.position,
                f64::from(seconds),
                selection,
            );
        }
        // Meshes and textures go to the GPU on the renderer's upload thread
        // and appear a few frames later, rather than stalling the frame
        // that first draws them: turning the camera toward what's not on
        // the GPU yet (or not drawn lately) never freezes the editor.
        target.renderer.set_background_uploads(true);
        // What the camera turned away from stays on the GPU while it fits
        // the budgets: turning back shows it at once, not a few frames on.
        target.renderer.set_keep_undrawn(true);
        // Its frames are shown: never more than one waiting behind the
        // one the GPU draws, however early the next frame starts
        // (`EditorApp::pace_display`).
        target.renderer.set_one_frame_ahead(true);
        let render_started = Instant::now();
        // Blueprint textures are for building by: the game never shows them.
        assets.set_blueprint(
            (!game_playing)
                .then(crate::prototype::blueprint_image)
                .flatten(),
        );
        let mut draw_list =
            axcenity_scene::build_draw_list_posed(world, assets, camera, poses, &mut self.terrain);
        // In Play, a camera scripts rolled tilts the picture as the player's does.
        draw_list.view.up = play_camera.and_then(|play| play.shown.up());
        draw_list.view.projection = shown_view.projection;
        // Looking through a Camera draws with its lens (physical depth of
        // field, manual exposure, shutter angle).
        // Placing a Camera (Look through while editing), it doesn't shake.
        let (through, shake_at) = match play_camera {
            Some(play) => (play.through, play.shake_at),
            None => (self.looking_through.map(|(id, _)| id), None),
        };
        if let Some(through) = through {
            axcenity_scene::look_through_camera(&mut draw_list, world, through, shake_at);
        }
        self.particles.draw(&mut draw_list, world, assets);
        self.particles.add_weather(&mut draw_list);
        if !game_playing && let Some(cut) = self.section {
            let whole = section::whole_items(world);
            section::cut_open(&mut draw_list, cut, &mut self.section_boxes, &whole);
        }
        if !game_playing {
            self.phase_marks.tint(&mut draw_list, self.phase_view);
        }
        let grid_spec = (show_grid && !game_playing).then(|| grid::spec(world, snap.grid_step()));
        draw_list.grid = grid_spec.as_ref().map(|spec| {
            let now = ui.input(|input| input.time);
            let glowing = self.grid_glow.update(world, camera.position, now);
            let tint = grid::tint(world, selected, glowing);
            let mut plane = grid::plane(spec, camera.position, grid_strength, tint);
            // On the Sketch view's paper the grid is drawn in its ink.
            if view_mode == ViewMode::Debug(axcenity_render::DebugView::Sketch) {
                plane.color = grid::sketch_line_color(&self.sketch_paper.style());
            }
            plane
        });
        move_overlay::ghost_moving(&mut draw_list, &moving_parts(self.drag.as_ref(), world));
        // What a click would make, see-through, blue or red.
        if !game_playing && let Some(ghost) = self.ghost.ghost() {
            ghost.add_to(&mut draw_list, world);
        }
        if !game_playing && let Some(ghost) = self.road_ghost.ghost() {
            ghost.add_to(&mut draw_list, world);
        }
        // The game's Screens: hidden while editing unless asked for, so
        // its HUD isn't over the scene being built (P3.2).
        if game_ui {
            draw_list.ui = ui_layout.draw_items.clone();
        }
        // ProximityPrompts beneath the game's Screens, then the hotbar, the
        // ability bar, the quest tracker and dialogue box, the leaderboard
        // and the chat window over them, drawn as the player draws them.
        axcenity_ui::add_overlays(
            &mut draw_list.ui,
            world,
            &axcenity_ui::OverlayView {
                inventory: hotbar,
                abilities: &ability_bar,
                quests: &quests,
                dialogue: dialogue.as_ref(),
                leaderboard,
                chat: chat
                    .as_ref()
                    .map(|(lines, typing)| (lines.as_slice(), typing.as_deref())),
                prompts: &prompts,
                menu_open,
                cutscene,
                captions: &captions,
                touch_covered: &[],
            },
            stylesheets,
            &camera,
            width,
            height,
        );
        draw_list.ui.extend(console);
        axcenity_scene::attach_ui_textures(&mut draw_list.ui, assets);
        let shown_time = shader_time(ui, &draw_list);
        // In Play, the game's clock (AP1c), so the drawn waves are the
        // ones what floats rides.
        draw_list.time = if game_playing {
            world.game_clock() as f32
        } else {
            shown_time
        };
        // Behind the loading screen, everything in the world is sent, seen
        // from here or not, so the editor is ready to look around in.
        if self.opening {
            target.renderer.preload(&draw_list);
        }
        // What an edit made again (a road's pieces, an undo) goes to the
        // GPU in the frame that draws it, so what it replaces shows till
        // then: left to the upload thread, a road made again showed only
        // its curbs for a few frames, the grass where its sidewalks were.
        let mut at_once = self.terrain.replaced_meshes().to_vec();
        // And a ghost made again: left to the upload thread, a road's
        // ghost blinked out for a few frames each time the mouse moved it
        // (Paul 2026-12-30, "flickering and stuttering").
        let ghosts = [self.ghost.key(), self.road_ghost.key()];
        if ghosts != self.ghosts_sent {
            self.ghosts_sent = ghosts;
            for ghost in [self.ghost.ghost(), self.road_ghost.ghost()].into_iter().flatten() {
                at_once.extend(ghost.mesh_keys());
            }
        }
        target.renderer.upload_at_once(&at_once);
        if let Err(error) = target.renderer.render(&draw_list) {
            log::error!("could not render the viewport: {error:#}");
        }
        if view_mode != ViewMode::Debug(axcenity_render::DebugView::Overdraw) {
            self.overdraw = None;
        } else if std::mem::take(&mut self.measure_overdraw) {
            // Reading the picture back waits for the GPU: only on request.
            let (width, height) = target.renderer.size();
            self.overdraw = Some(axcenity_render::OverdrawStats::from_pixels(
                &target.renderer.read_pixels(),
                width,
                height,
            ));
        }
        let shader_errors = target.renderer.take_shader_errors();
        let stats = target.renderer.stats();
        // Automatic exposure eases over a second or two: draw until it's
        // there, though nothing else moves.
        if stats.exposure_adapting {
            ui.ctx().request_repaint();
        }
        let render = RenderCost {
            // Work, not the wait for an earlier frame on the GPU.
            cpu: render_started.elapsed().saturating_sub(stats.gpu_wait),
            lights: draw_list.lights.len(),
            stats,
        };
        let whole_texture = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter()
            .image(target.texture_id, rect, whole_texture, egui::Color32::WHITE);
        let eye = camera.position;
        // Only gathered once something selected needs them.
        let occluders = std::cell::LazyCell::new(|| axcenity_scene::Occluders::of(world));
        for &id in selection {
            if Some(id) != selected {
                if let Some(element) = ui_layout.element(id) {
                    let outline = egui::Rect::from_min_size(
                        rect.min + egui::vec2(element.rect.x, element.rect.y) / pixels_per_point,
                        egui::vec2(element.rect.width, element.rect.height) / pixels_per_point,
                    );
                    ui.painter_at(rect).rect_stroke(
                        outline,
                        0.0,
                        egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR),
                        egui::StrokeKind::Middle,
                    );
                }
                paint_selection_box(ui, rect, &screen, &occluders, id, eye);
            }
        }
        if let Some(selected) = selected {
            paint_selection_box(ui, rect, &screen, &occluders, selected, eye);
        }
        if play_camera.is_none() {
            plants::paint_plant_boxes(ui, rect, &screen, world, assets, eye, plants);
            scatter_pieces::paint_piece_boxes(ui, rect, &screen, world, pieces);
        }
        if play_camera.is_none() {
            for member in others {
                paint_member_selection(ui, rect, &screen, &occluders, eye, member);
            }
        }
        let painter = ui.painter_at(rect);
        for marker in &markers {
            let chosen = selection.contains(&marker.id)
                || marker.part.is_some_and(|part| selection.contains(&part));
            match marker.kind {
                MarkerKind::Emitter => {}
                MarkerKind::Camera => {
                    paint_camera_view(&painter, &screen, marker, chosen, rect.aspect_ratio());
                }
                _ if chosen || light_cones => {
                    paint_light_reach(&painter, &screen, world, marker, chosen);
                }
                _ => {}
            }
        }
        paint_lights(ui, rect, &lights, selected, pointer);
        if !light_handles.is_empty() {
            self.light_handle_label = light_handles::paint(
                &painter,
                &screen,
                rect,
                &markers,
                &light_handles,
                (self.light_handle_hover, self.light_handle_drag),
                self.camera.forward(),
            );
        }
        crate::constraints::paint(
            &ui.painter_at(rect),
            &screen,
            world,
            selection,
            overlays.constraints,
        );
        if !game_playing {
            underlay::paint(&ui.painter_at(rect), &screen, &self.underlays, floor_plan);
        }
        if !game_playing {
            // Every Fracture in the selection, so a Model just made
            // breakable shows its pieces without picking a part.
            let fractures = crate::fracture_view::all_shown(world, selection);
            self.fracture_view.retain(|id, _| fractures.contains(id));
            for fracture in fractures {
                if let Some(view) = self
                    .fracture_view
                    .entry(fracture)
                    .or_default()
                    .connections(world, assets, fracture)
                {
                    crate::fracture_view::paint(&ui.painter_at(rect), &screen, view);
                }
            }
        }
        if tool.is_some() && self.junction_outline.len() > 2 {
            let painter = ui.painter_at(rect);
            let stroke = egui::Stroke::new(2.5_f32, crate::theme::overlay::SELECTED);
            let n = self.junction_outline.len();
            for i in 0..n {
                let (a, b) = (self.junction_outline[i], self.junction_outline[(i + 1) % n]);
                if let Some(segment) = screen.line(a, b) {
                    painter.line_segment(segment, stroke);
                }
            }
        }
        if tool.is_some() {
            let adding = self
                .spline_drag
                .filter(|drag| drag.add)
                .and_then(|drag| Some((drag.point, drag.at?)));
            crate::splines::paint(
                &ui.painter_at(rect),
                &screen,
                world,
                spline_editing,
                selection,
                adding,
                ui.input(|input| input.pointer.hover_pos())
                    .filter(|at| rect.contains(*at)),
            );
            crate::splines::paint_segments(
                &ui.painter_at(rect),
                &screen,
                world,
                &self.spline_segments,
            );
            if let Some(reshaping) = &self.road_reshaping {
                road::paint_reshaping(&ui.painter_at(rect), &screen, reshaping);
            }
            for being in &self.roads_being_made {
                road::paint_reshaping(&ui.painter_at(rect), &screen, &being.outline);
            }
            road::paint_join_ends(
                &ui.painter_at(rect),
                &screen,
                &self.road_join_ends,
                self.spline_drag.and_then(|drag| drag.at),
            );
            if let Some(handle) = &self.lift_handle {
                road::paint_lift_handle(&ui.painter_at(rect), &screen, handle);
            }
            if lane_lines.is_some() {
                self.lane_lines.paint(&ui.painter_at(rect));
            }
            floor_plan::paint(
                &ui.painter_at(rect),
                &screen,
                world,
                floor_plan,
                selection,
                &self.plan,
            );
            if let Some(ghost) = self.ghost.ghost() {
                let pointer = ui.input(|input| input.pointer.latest_pos());
                ghost.paint(&ui.painter_at(rect), &screen, pointer);
            }
            sketch::paint(
                &ui.painter_at(rect),
                &screen,
                world,
                sketch_editing,
                selection,
                &self.sketch,
            );
        }
        if overlays.any() {
            paint_debug_overlays(
                &ui.painter_at(rect),
                &screen,
                world,
                assets,
                overlays,
                debug_rays,
                eye,
            );
        }
        if overlays.nav_mesh
            && let Some(mesh) = nav_mesh
        {
            paint_nav_mesh(&ui.painter_at(rect), &screen, mesh, eye);
        }
        if overlays.agent_paths {
            paint_agent_paths(&ui.painter_at(rect), &screen, agent_paths);
        }
        if overlays.clearances
            && let Some(clearances) = clearances
        {
            clearance::paint(&ui.painter_at(rect), &screen, rect, clearances);
        }
        // Review pins' labels and dimension lines, while editing.
        if !game_playing && play_camera.is_none() {
            annotations::paint(&ui.painter_at(rect), &screen, world, selection);
        }
        if !game_playing && let Some(cut) = section_cut {
            section::paint(&ui.painter_at(rect), &screen, cut);
        }
        // The sun's day, while Lighting is selected (its Time of Day rows).
        if !game_playing
            && selected == Some(world.lighting())
            && let Some(lighting) = world.get(world.lighting())
        {
            sun_path::paint(&ui.painter_at(rect), &screen, lighting, self.camera.focus());
        }
        if overlays.skeletons {
            let drawn = skeleton_overlay::skeletons(world, assets, poses, eye);
            skeleton_overlay::paint(&ui.painter_at(rect), &screen, world, &drawn, selection);
            let paths = skeleton_overlay::paths(world, eye);
            skeleton_overlay::paint_paths(&ui.painter_at(rect), &screen, &paths);
        }
        if !plugin_drawings.is_empty() {
            plugin_drawings::paint(&ui.painter_at(rect), &screen, &plugin_drawings);
        }
        if !plugin_handles.is_empty() {
            plugin_handles::paint_handles(
                &ui.painter_at(rect),
                &screen,
                &plugin_handles,
                self.handle_drag,
            );
        }
        if let Some(physics) = physics {
            paint_physics(&ui.painter_at(rect), &screen, physics, overlays);
        }
        if overlays.streaming {
            self.streaming_overlay.paint(ui, rect, &screen, world, eye);
        } else {
            self.streaming_overlay.clear();
            if game_playing && let Some(settings) = self.terrain.streaming.settings() {
                paint_streaming_radius(&ui.painter_at(rect), &screen, settings, eye);
            }
        }
        if overlays.light_probes {
            probe_overlay::paint(ui, rect, &screen, world, assets, stale_light_probes, eye);
        }
        let below_bar = egui::Rect::from_min_max(rect.min + egui::vec2(0.0, top_inset), rect.max);
        if view_mode == ViewMode::Acoustics {
            self.acoustics_view
                .paint(ui, rect, below_bar, &screen, world, assets, selection, eye);
        } else {
            self.acoustics_view.clear();
        }
        if legend::paint(
            ui,
            below_bar,
            (view_mode, world),
            &render.stats,
            self.overdraw.as_ref(),
        ) {
            self.measure_overdraw = true;
        }
        // Hiding the badge also ends its Compare, so nothing stays hidden
        // with no way back.
        // Folding it away too.
        if !show_ray_badge || scene_folds::is_folded(ui.ctx(), scene_folds::RAY_BADGE) {
            self.rays_hidden = false;
        }
        if let Some(badge) = show_ray_badge
            .then(|| {
                ray_badge::badge(
                    target.renderer.graphics(),
                    graphics.ray_tracing(),
                    axcenity_render::adapters::adapter_can_ray_trace(),
                    axcenity_render::adapters::ray_tracing_override(),
                    self.rays_hidden,
                    &render.stats.ray_tracing,
                )
            })
            .flatten()
        {
            match ray_badge::paint(ui, rect, &badge, ray_badge::bottom(ui.ctx(), rect)) {
                Some(ray_badge::Click::Restart) => self.restart_requested = true,
                Some(ray_badge::Click::Compare) => self.rays_hidden = !self.rays_hidden,
                None => {}
            }
        }
        if let Some(frozen) = self.frozen_culling {
            paint_culling(
                &ui.painter_at(rect),
                &screen,
                target.renderer.culling_bounds(),
                frozen,
                camera,
                width as f32 / height.max(1) as f32,
            );
        }
        let painter = ui.painter_at(rect);
        for &pose in preview {
            for (a, b) in crate::angular::box_edges(pose) {
                if let Some(line) = screen.line(a, b) {
                    painter.line_segment(line, egui::Stroke::new(1.5_f32, PREVIEW_COLOR));
                }
            }
        }
        // On the Sketch view's paper the handles get a dark edge, so the
        // blue one reads on Blueprint and every one on Grey.
        if view_mode == ViewMode::Debug(axcenity_render::DebugView::Sketch) {
            gizmo::paint_outlined(&ui.painter_at(rect), &drag.shapes, drag.highlighted);
        } else {
            gizmo::paint(&ui.painter_at(rect), &drag.shapes, drag.highlighted);
        }
        if let Some((pivot, editing_pivot)) = drag.pivot_indicator {
            gizmo::paint_pivot_indicator(&ui.painter_at(rect), &screen, pivot, editing_pivot);
        }
        if move_guide && let Some(report) = self.drag_report() {
            move_overlay::paint(&ui.painter_at(rect), &screen, rect, report);
        }
        // A number typed over the drag, by the cursor (`exact.rs`).
        if let Some(reading) = self.measurements().filter(|reading| reading.live)
            && let Some(typed) = reading.typed
            && let Some(at) = ui.input(|input| input.pointer.latest_pos())
        {
            exact::paint_label(&ui.painter_at(rect), rect, at, reading.measure, typed);
        }
        if let (Some(brush), Some(point)) = (brush, terrain.and_then(|t| t.point)) {
            paint_terrain_brush(&ui.painter_at(rect), &screen, world, brush, point);
        }
        if let Some(ghost) = terrain_ghost.filter(|_| brush.is_some()) {
            let at = ui.input(|input| input.pointer.latest_pos());
            overlays::paint_terrain_ghost(&ui.painter_at(rect), &screen, ghost, at);
        }
        if let Some(ghost) = ground_ghost {
            overlays::paint_terrain_ghost(&ui.painter_at(rect), &screen, ghost, None);
        }
        // Handles only show with a tool, so not during Play, but the
        // outline always does.
        if let Some(handles) = &handles {
            let painter = ui.painter_at(rect);
            match tool {
                Some(_) => {
                    handles.paint(&painter, SELECTION_COLOR, drag.ui_highlighted);
                    let parent = world
                        .get(handles.element.id)
                        .and_then(|instance| instance.parent())
                        .and_then(|id| ui_layout.element(id))
                        .map(|element| {
                            egui::Rect::from_min_size(
                                rect.min
                                    + egui::vec2(element.rect.x, element.rect.y) / pixels_per_point,
                                egui::vec2(element.rect.width, element.rect.height)
                                    / pixels_per_point,
                            )
                        });
                    handles.paint_measures(&painter, rect, parent, pixels_per_point);
                }
                None => {
                    painter.rect_stroke(
                        handles.rect,
                        0.0,
                        egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR),
                        egui::StrokeKind::Middle,
                    );
                }
            }
        }
        if let Some(edit) = &drag.ui_edit {
            ui_handles::paint_guides(
                &edit.guides,
                &ui.painter_at(rect),
                rect.min,
                pixels_per_point,
            );
        }
        // Printed distances show only while a part is moving.
        let moving = self
            .drag_report()
            .is_some_and(|report| report.measures_studs());
        if let Some(spec) = grid_spec.as_ref().filter(|_| moving) {
            self.grid_labels.update(
                world,
                spec,
                &screen,
                camera.position,
                grid::focus(spec, &screen, rect, camera.position),
                ui.input(|input| input.time),
            );
            self.grid_labels
                .paint(&ui.painter_at(rect), &screen, rect, spec);
        }
        self.paint_speed_popup(ui, rect);
        // While editing, the view cube says which way the camera faces, and
        // a click on a face, edge or corner looks from that side.
        let order = ui.layer_id().order;
        // Folded, the cube is a round button in the corner (`scene_folds`).
        let cube_tab = editing && show_cube && cube_folded;
        if cube_tab {
            scene_folds::tab(
                ui.ctx(),
                scene_folds::Tab {
                    name: scene_folds::VIEW_CUBE,
                    icon: icons::CUBE,
                    tip: tr("Show the view cube"),
                    at: rect.right_top() + egui::vec2(-10.0, 10.0),
                    pivot: egui::Align2::RIGHT_TOP,
                    scene: rect,
                    order,
                },
            );
        }
        if cube {
            scene_folds::fold_corner(
                ui.ctx(),
                scene_folds::VIEW_CUBE,
                rect.right_top() + egui::vec2(-4.0, 4.0),
                egui::Align2::RIGHT_TOP,
                rect,
                order,
                tr("Fold the view cube away"),
            );
            view_cube::paint(ui, rect, self.camera.forward(), cube_hit);
            if let Some(hit) = cube_hit.filter(|_| response.clicked()) {
                let side = match hit {
                    view_cube::CubeHit::Side(side) => side,
                    view_cube::CubeHit::Home => view_cube::home_side(),
                };
                // Swung round smoothly, as in Fusion; at once when motion
                // is reduced.
                let to = view_cube::looking_from(&self.camera, side);
                let seconds = if ui.ctx().global_style().animation_time > 0.0 {
                    view_cube::SWING_SECONDS
                } else {
                    0.0
                };
                let now = ui.input(|input| input.time);
                self.swing = Some(view_cube::Swing::new(self.camera, to, now, seconds));
                ui.ctx().request_repaint();
            }
        }
        // While editing, the wind dial shows the world's wind on the
        // ground, under the cube, and dragging on it sets it.
        let dial_top = if cube {
            wind_dial::TOP_UNDER_CUBE
        } else if cube_tab {
            wind_dial::TOP_UNDER_TAB
        } else {
            wind_dial::TOP_ALONE
        };
        let dial_folded = scene_folds::is_folded(ui.ctx(), scene_folds::WIND_DIAL);
        if editing && show_wind_dial && dial_folded {
            scene_folds::tab(
                ui.ctx(),
                scene_folds::Tab {
                    name: scene_folds::WIND_DIAL,
                    icon: icons::WIND,
                    tip: tr("Show the wind dial"),
                    at: rect.right_top() + egui::vec2(-10.0, dial_top),
                    pivot: egui::Align2::RIGHT_TOP,
                    scene: rect,
                    order,
                },
            );
        }
        let wind = (editing && show_wind_dial && !dial_folded)
            .then(|| {
                let now = world
                    .get(world.workspace())
                    .and_then(|workspace| workspace.property("GlobalWind"))
                    .and_then(Value::as_vector3)
                    .unwrap_or_default();
                wind_dial::show(ui, rect, self.camera.forward(), now, dial_top)
            })
            .flatten();
        // The buttons along the Spline being edited: each stretch's menu
        // (add a point, Curve, Straight, Break), clear of its points, the
        // height knob and the transform handles.
        self.stretch_buttons.clear();
        self.stretch_button_rects.clear();
        self.handle_shapes.clone_from(&drag.shapes);
        let segment_bar = spline_editing.filter(|_| editing).and_then(|spline| {
            let knob: Vec<egui::Pos2> = self
                .lift_handle
                .iter()
                .filter_map(|handle| road::lift_knob_at(&screen, handle.at))
                .collect();
            self.stretch_buttons =
                segment_bar::buttons(rect, &screen, world, spline, &knob, &drag.shapes)
                    .into_iter()
                    .map(|button| (button.start, button.at))
                    .collect();
            segment_bar::show(
                ui,
                rect,
                &screen,
                world,
                spline,
                &self.spline_segments,
                &knob,
                &drag.shapes,
                &mut self.stretch_button_rects,
            )
        });
        // Two tracks close end to end: join them, right at the gap.
        let join_button = track_join
            .filter(|_| editing)
            .and_then(|(at, railway)| {
                segment_bar::join_tracks_button(ui, rect, &screen, at, railway)
            });
        // A route to another road's end: offered, or shown to build.
        let route_button = route.as_ref().filter(|_| editing).and_then(|route| {
            if let Some(outline) = &route.outline {
                road::paint_reshaping_strip(&ui.painter_at(rect), &screen, outline);
            }
            segment_bar::route_buttons(ui, rect, &screen, route)
        });
        if let Some(area) = self.box_being_dragged(ui) {
            if let Some(preview) = &self.box_preview {
                box_select::paint_preview(ui, rect, &screen, &occluders, eye, preview, selection);
            }
            box_select::paint(&ui.painter_at(rect), area);
        }
        let drop = self.drop_target(ui, rect, &screen, world, assets, &ui_scene);
        if let Some(target) = &drop
            && let Some(at) = screen.point(target.point)
        {
            let painter = ui.painter_at(rect);
            painter.circle_stroke(at, 9.0, egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR));
            painter.circle_filled(at, 3.0, SELECTION_COLOR);
        }
        let surface = match measuring {
            Some(_) => None,
            None if pulling
                || light_place.is_some()
                || piece_place.is_some()
                || face_tool_kind.is_some()
                || guide_tool_kind.is_some()
                || road_width.is_some()
                || utility_roads.is_some()
                || line_adding.is_some() =>
            {
                None
            }
            None => picking.and_then(|first| {
                self.surface_input(ui, &response, rect, &screen, world, (first, snap.points))
            }),
        };
        let light_drop = light_place
            .filter(|_| !light_busy)
            .and_then(|class| self.light_place_input(ui, &response, rect, &screen, world, class));
        let piece_drop =
            piece_place.is_some_and(|name| self.piece_place_input(ui, &response, rect, name));
        let measure = measuring.and_then(|view| {
            self.measure_input(ui, &response, rect, &screen, world, (view, snap.points))
        });
        let pull = if pulling {
            let step = if snap.move_on { snap.move_step } else { 0.0 };
            let action = self
                .pull
                .input(ui, &response, &screen, world, section_cut, step);
            pull::paint(&ui.painter_at(rect), &screen, &self.pull);
            action
        } else {
            self.pull.stop();
            None
        };
        let face_action = if let Some(kind) = face_tool_kind {
            let step = if snap.move_on { snap.move_step } else { 0.0 };
            let action =
                self.face_tool
                    .input(ui, &response, &screen, world, section_cut, kind, step);
            face_tool::paint(&ui.painter_at(rect), &screen, &self.face_tool);
            action
        } else {
            self.face_tool.stop();
            None
        };
        // Guides show while editing, whatever tool is on.
        if !game_playing && play_camera.is_none() {
            guide_tool::paint_guides(&ui.painter_at(rect), &screen, world);
        }
        let guide_action = if let Some(kind) = guide_tool_kind {
            let steps = (
                if snap.move_on { snap.move_step } else { 0.0 },
                if snap.rotate_on {
                    snap.rotate_step
                } else {
                    0.0
                },
            );
            let action =
                self.guide_tool
                    .input(ui, &response, &screen, world, section_cut, kind, steps);
            guide_tool::paint(&ui.painter_at(rect), &screen, &self.guide_tool);
            action
        } else {
            self.guide_tool.stop();
            None
        };
        let road_action = if let Some(drawing) = road_width {
            let step = if snap.rotate_on {
                snap.rotate_step
            } else {
                0.0
            };
            // A selection box has the left button: no road point.
            let action = if box_taken {
                None
            } else {
                self.road_tool
                    .input(ui, &response, &screen, world, step, drawing)
            };
            road::paint(&ui.painter_at(rect), &screen, &self.road_tool, &drawing);
            action
        } else {
            self.road_tool.stop();
            None
        };
        let utility_action = if let Some(roads) = utility_roads {
            let action = if box_taken {
                None
            } else {
                self.utility_line.input(ui, &response, &screen, roads)
            };
            utility_line::paint(&ui.painter_at(rect), &screen, &self.utility_line, roads);
            action
        } else {
            self.utility_line.stop();
            None
        };
        let line_action = if let Some(view) = line_adding {
            if box_taken {
                None
            } else {
                self.line_tool.input(ui, &response, &screen, view)
            }
        } else {
            self.line_tool.stop();
            None
        };
        if let Some(view) = transit_line {
            line_tool::paint(&ui.painter_at(rect), &screen, &self.line_tool, view);
        }
        if let Some(ghost) = &self.station_place {
            line_tool::paint_station_place(&ui.painter_at(rect), &screen, ghost);
        }
        let plugin_mouse = plugin_mouse
            .filter(|_| play_camera.is_none())
            .and_then(|_| self.plugin_input(ui, &response, &screen, world));
        if let Some(typed) = self.light_typing_box(ui, &screen, &light_handles) {
            light_edit = Some(typed);
        }
        let light_aim = if editing {
            self.light_aim_menu(&response, &screen, world, &markers, selection)
        } else {
            self.light_aim_at = None;
            None
        };
        let (grass, clicked_grass) = if editing {
            self.grass_menu(&response, &screen, world, assets, clicked.as_ref())
        } else {
            self.grass_menu_at = None;
            (None, false)
        };
        ViewportOutput {
            clicked,
            activated,
            game_input,
            ui_events: self.ui.take_events(),
            text_box,
            viewport_clicked: playing,
            ui_warnings: ui_layout.warnings,
            scrolled,
            widget_values,
            drag: drag.edit,
            plant_drag,
            piece_drag,
            ui_drag: drag.ui_edit,
            drag_released: drag.released || spline_released || plan_released || sketch_released,
            drag_copy: drag.released && drag.copy,
            drag_cancelled: drag.cancelled,
            drop,
            terrain,
            surface,
            measure,
            pull,
            face_tool: face_action,
            guide_tool: guide_action,
            road_tool: road_action,
            utility_line: utility_action,
            line_tool: line_action,
            station_drag: drag.station,
            spline: spline.or(segment_bar).or(join_button).or(route_button),
            lane_line,
            plan,
            sketch,
            plugin_mouse,
            plugin_handle,
            light_edit,
            light_drop,
            piece_drop,
            light_aim,
            grass,
            clicked_grass,
            render: Some(render),
            shader_errors,
            wind,
            boxed,
        }
    }

    /// Shows the flying speed in the middle of the viewport for a moment
    /// after it changes, then fades it out.
    fn paint_speed_popup(&self, ui: &egui::Ui, rect: egui::Rect) {
        let Some(changed_at) = self.speed_changed_at else {
            return;
        };
        let opacity = popup_opacity(ui.input(|input| input.time) - changed_at);
        if opacity <= 0.0 {
            return;
        }
        // egui only redraws when something happens, so ask for the frames
        // that keep the pop-up up and fade it.
        ui.ctx().request_repaint();

        let painter = ui.painter_at(rect);
        // A dark scrim, not the theme's colours: it has to read over
        // whatever the scene shows.
        let galley = painter.layout_no_wrap(
            speed_label(self.camera.speed()),
            egui::FontId::new(theme::type_scale::HEADING, crate::theme::medium_family()),
            egui::Color32::WHITE.gamma_multiply(opacity),
        );
        let background =
            egui::Rect::from_center_size(rect.center(), galley.size() + egui::vec2(28.0, 14.0));
        let shade = egui::Color32::from_black_alpha((160.0 * opacity) as u8);
        painter.rect_filled(background, 8.0, shade);
        painter.rect_stroke(
            background,
            8.0,
            egui::Stroke::new(
                1.0_f32,
                egui::Color32::from_white_alpha((28.0 * opacity) as u8),
            ),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            rect.center() - galley.size() / 2.0,
            galley,
            egui::Color32::WHITE,
        );
    }
}

/// Where `ray` meets the ground of the Terrain `terrain`.
pub fn ground_point(world: &World, terrain: InstanceId, ray: axcenity_scene::Ray) -> Option<Vec3> {
    let placement = axcenity_terrain::Placement::of(world.get(terrain)?)?;
    let data = world.terrain(terrain)?;
    let distance = axcenity_terrain::raycast::raycast(data, &placement, ray.origin, ray.direction)?;
    Some(ray.at(distance))
}

/// Seconds since the editor started, for surface shaders that move,
/// clouds the wind carries and plants it sways. While `list` has any of
/// them, frames keep being drawn.
pub fn shader_time(ui: &egui::Ui, list: &axcenity_render::DrawList) -> f32 {
    let windy = list.wind.x != 0.0 || list.wind.z != 0.0;
    let moving = list.clouds.is_moving()
        || list
            .items
            .iter()
            .any(|item| item.material.surface_shader.is_some() || (windy && item.sway.is_some()));
    if moving {
        // Swaying plants and drifting clouds are drawn as fast as frames
        // can be, touched or not: the frame rate shown is then the scene's,
        // which is what benchmarking the engine needs (Paul, 2026-11-27).
        // It used to rest at a slower pace while nobody touched the editor,
        // which the viewport bar marked "(idle)". A still scene still
        // draws nothing until something changes.
        ui.ctx().request_repaint();
    }
    ui.input(|input| input.time) as f32
}

/// How far a part must be from how it started to count as changed.
const CHANGED: f32 = 0.0005;

/// While parts are being moved, resized or turned: each moving piece's
/// `(item_id, current_world_position, transform_back_to_start)`. Capsules
/// emit three draw items (cylinder + two end spheres) with `item_id == 0`,
/// so we include all three piece centers so the whole capsule ghosts together.
fn moving_parts(drag: Option<&Dragging>, world: &World) -> Vec<(u64, Vec3, Mat4)> {
    let now_of = |id: InstanceId| Pose::of(world.get(id)?);
    let starts: Vec<(InstanceId, Pose)> = match drag {
        Some(Dragging::Handle(drag)) => drag.starts().to_vec(),
        Some(Dragging::Body(place, others)) => std::iter::once((place.part, place.start))
            .chain(others.iter().copied())
            .filter_map(|(id, position)| {
                Some((
                    id,
                    Pose {
                        position,
                        ..now_of(id)?
                    },
                ))
            })
            .collect(),
        _ => return Vec::new(),
    };
    let matrix =
        |pose: Pose| Mat4::from_scale_rotation_translation(pose.size, pose.rotation, pose.position);
    let mut out = Vec::new();
    for (id, start) in starts {
        let Some(now) = now_of(id) else { continue };
        let changed = now.position.distance(start.position) >= CHANGED
            || (now.size - start.size).length() >= CHANGED
            || now.rotation.angle_between(start.rotation) >= CHANGED;
        if !changed {
            continue;
        }
        let item_id = axcenity_scene::item_id(id);
        let back = matrix(start) * matrix(now).inverse();
        out.push((item_id, now.position, back));
        // A Capsule is rendered as a center cylinder plus two end-cap spheres
        // offset along its local X axis by `((length - diameter) / 2).max(0)`.
        let is_capsule = world
            .get(id)
            .and_then(|inst| inst.property("Shape"))
            .and_then(axcenity_core::Value::as_part_type)
            == Some(axcenity_core::PartType::Capsule);
        if is_capsule {
            let diameter = now.size.y.min(now.size.z);
            let half_span = ((now.size.x - diameter) / 2.0).max(0.0);
            if half_span > 0.0 {
                let axis = now.rotation * Vec3::X;
                out.push((item_id, now.position - axis * half_span, back));
                out.push((item_id, now.position + axis * half_span, back));
            }
        }
    }
    out
}

fn start_camera() -> FlyCamera {
    // `AXCENITY_START_CAMERA=x,y,z,x,y,z` (where from, then looking at
    // where) starts a timed run from a chosen view (`docs/benchmarks.md`).
    let asked = std::env::var("AXCENITY_START_CAMERA").ok();
    match asked.as_deref().and_then(camera_from) {
        Some((position, target)) => FlyCamera::looking_at(position, target),
        None => FlyCamera::looking_at(START_CAMERA_POSITION, Vec3::ZERO),
    }
}

/// A camera's place and what it looks at, from `x,y,z,x,y,z`.
fn camera_from(text: &str) -> Option<(Vec3, Vec3)> {
    let numbers: Vec<f32> = text
        .split(',')
        .map(|number| number.trim().parse().ok())
        .collect::<Option<_>>()?;
    let [px, py, pz, tx, ty, tz] = numbers[..] else {
        return None;
    };
    let (position, target) = (Vec3::new(px, py, pz), Vec3::new(tx, ty, tz));
    (position.is_finite() && target.is_finite() && position != target).then_some((position, target))
}

#[cfg(test)]
mod start_camera_tests {
    use super::*;

    #[test]
    fn a_start_camera_is_six_numbers_from_and_toward() {
        assert_eq!(
            camera_from("-20, 4.14,64.5,-19.37,4.08,63.73"),
            Some((Vec3::new(-20.0, 4.14, 64.5), Vec3::new(-19.37, 4.08, 63.73)))
        );
        assert_eq!(camera_from("1,2,3"), None);
        assert_eq!(camera_from("1,2,3,4,5,six"), None);
        assert_eq!(camera_from("1,2,3,1,2,3"), None, "looking nowhere");
        assert_eq!(camera_from("1,2,3,4,5,nan"), None);
    }
}

/// Where a newly opened project's camera starts, as the renderer takes it.
pub fn start_view() -> axcenity_render::Camera {
    start_camera().to_render_camera()
}

/// How visible the speed pop-up is, from 1 (fully) to 0 (gone), `age`
/// seconds after the speed last changed.
/// The egui cursor for a CSS cursor name, as a ClickDetector's
/// `CursorIcon` gives it. A name it doesn't know is the pointing hand.
fn css_cursor(name: &str) -> egui::CursorIcon {
    match name.trim().to_ascii_lowercase().as_str() {
        "default" | "auto" => egui::CursorIcon::Default,
        "none" => egui::CursorIcon::None,
        "help" => egui::CursorIcon::Help,
        "wait" => egui::CursorIcon::Wait,
        "progress" => egui::CursorIcon::Progress,
        "crosshair" => egui::CursorIcon::Crosshair,
        "cell" => egui::CursorIcon::Cell,
        "text" => egui::CursorIcon::Text,
        "move" => egui::CursorIcon::Move,
        "not-allowed" => egui::CursorIcon::NotAllowed,
        "grab" => egui::CursorIcon::Grab,
        "grabbing" => egui::CursorIcon::Grabbing,
        "zoom-in" => egui::CursorIcon::ZoomIn,
        "zoom-out" => egui::CursorIcon::ZoomOut,
        _ => egui::CursorIcon::PointingHand,
    }
}

fn popup_opacity(age: f64) -> f32 {
    let fading = (age - POPUP_SECONDS) / POPUP_FADE_SECONDS;
    (1.0 - fading).clamp(0.0, 1.0) as f32
}

/// The pop-up text, with a decimal only for slow speeds where it matters.
fn speed_label(speed: f32) -> String {
    if speed < 10.0 {
        tr_args(
            "Fly speed: {speed} units/s",
            &[("speed", &format!("{:.1}", speed))],
        )
    } else {
        tr_args(
            "Fly speed: {speed} units/s",
            &[("speed", &format!("{:.0}", speed))],
        )
    }
}

/// What's streamed while editing, once a frame outside Play. With Stream
/// While Editing on (roadmap R16.3), what Play would leave out around the
/// camera isn't drawn, but what's selected always is, so nothing being
/// edited vanishes. Off, editing shows everything, whatever Play streamed,
/// but the hidden data layers (R16.2).
fn stream_editing(
    streaming: &mut axcenity_scene::Streaming,
    world: &World,
    on: bool,
    focus: Vec3,
    seconds: f64,
    selection: &[InstanceId],
) {
    if on {
        streaming.step(world, focus, seconds);
        streaming.show_anyway(world, selection.iter().copied());
    } else if streaming.settings().is_some() {
        // Editing shows everything, whatever Play streamed, but the hidden
        // data layers.
        let layers = streaming.take_also_hidden();
        *streaming = axcenity_scene::Streaming::default();
        streaming.set_also_hidden(layers);
    }
}

/// Records a movement key press or release.
fn set_move_key(keys: &mut MoveKeys, key: egui::Key, pressed: bool) {
    let held = match key {
        egui::Key::W => &mut keys.forward,
        egui::Key::S => &mut keys.back,
        egui::Key::A => &mut keys.left,
        egui::Key::D => &mut keys.right,
        egui::Key::E => &mut keys.up,
        egui::Key::Q => &mut keys.down,
        _ => return,
    };
    *held = pressed;
}

/// While looking around, hides the cursor and keeps it in the window.
fn capture_mouse(ctx: &egui::Context, captured: bool) {
    capture_mouse_in(ctx, ctx.viewport_id(), captured);
}

/// [`capture_mouse`] in the OS window `window`.
fn capture_mouse_in(ctx: &egui::Context, window: egui::ViewportId, captured: bool) {
    // macOS can only hold the cursor still (`Locked`); Windows and X11 can
    // only keep it inside the window (`Confined`). Wayland can do both.
    let grab = match (captured, cfg!(target_os = "macos")) {
        (false, _) => egui::CursorGrab::None,
        (true, true) => egui::CursorGrab::Locked,
        (true, false) => egui::CursorGrab::Confined,
    };
    ctx.send_viewport_cmd_to(window, egui::ViewportCommand::CursorGrab(grab));
    ctx.send_viewport_cmd_to(window, egui::ViewportCommand::CursorVisible(!captured));
}

#[cfg(test)]
mod tests;

/// A plain Escape press, as a right click while drawing a line gives the
/// tools (shared rule 4: right click = Escape, only as a click).
fn escape_press() -> egui::Event {
    egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: Some(egui::Key::Escape),
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}
