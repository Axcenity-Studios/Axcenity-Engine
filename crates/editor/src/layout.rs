//! The editor's dockable panels, like Unity's: every panel is a tab that can
//! be dragged by its title onto another panel's tabs, to any side of one to
//! split it, or out into a floating window. Panels other than the Scene can
//! be closed and opened again from View > Panels or the Create tab's Panels group.
//!
//! Each open script is a tab too ([`Pane::Script`]), opened beside the Scene
//! or the script used last, so code can sit next to the viewport. Script
//! tabs follow `ScriptTabs` (see [`Layout::sync_scripts`]) and aren't saved.
//!
//! Dragging a tab off the edge of its window, or dropping it where a split
//! won't take it, puts it in an OS window of its own (`layout/floating.rs`).
//!
//! [`egui_dock`] does the docking. This module only says which panels exist,
//! how they start out, and how the layout is saved between runs.

use axcenity_locale::{tr, tr_ctx};
use std::collections::HashMap;

use eframe::egui;
use egui_dock::{DockState, NodeIndex};
use serde::{Deserialize, Serialize};

use crate::theme::{self, icons};

pub mod dock_chrome;
pub mod floating;
pub mod fold;
use floating::{FloatingWindow, Home, SavedWindow};
pub mod presets;
pub use presets::{Preset, SavedLayouts};

/// How tall a dock's row of tabs is, in points.
pub const TAB_BAR_HEIGHT: f32 = 30.0;

/// One dockable panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Pane {
    /// The viewport. It can be moved and closed but not floated; closed,
    /// it leaves the [`Pane::Welcome`] page in its place.
    Scene,
    /// The welcome page (`app/welcome.rs`): shown where the documents go
    /// whenever no document tab is open (the Scene closed and no script or
    /// editor tab), and gone again as soon as one opens.
    Welcome,
    Explorer,
    Properties,
    /// The log and the command line. Saved layouts from before it was
    /// the Console call it `Output`.
    #[serde(alias = "Output")]
    Console,
    Assets,
    /// The Animation window: the selected Animator's state machine and
    /// clips. Saved layouts from before v3 Phase 8 also had an `Animator`
    /// tab, which becomes this one.
    #[serde(alias = "Animator")]
    Animation,
    /// The UI Designer: a ScreenGui on an artboard at its design size
    /// (`ui_designer.rs`).
    UiDesigner,
    /// The Terrain Studio: sculpting, painting and generating terrains.
    Terrain,
    /// A palette of plants, props and models painted onto terrain
    /// (`scatter_pane.rs`). Starts closed; the ribbon's Models group opens it.
    Scatter,
    /// What the game costs during Play (`profiler.rs`).
    Profiler,
    /// The SoundGroups with live levels, mute and solo (`mixer.rs`, Phase
    /// 52).
    Mixer,
    /// Missing files, invalid references, import failures, and broken
    /// dependencies (`asset_check.rs`). Starts closed; Check Assets opens it.
    AssetCheck,
    /// The selected MeshPart's levels of detail (`lod_inspector.rs`).
    /// Starts closed.
    LodInspector,
    /// What makes the game slow, with the evidence and fixes (the
    /// `editor-advisor` crate, performance initiative PI-5). Starts closed.
    PerformanceAdvisor,
    /// Chatting with an AI model that works in the project through the
    /// MCP tools (`app/assistant.rs`). Starts closed.
    Assistant,
    /// A NavigationAgent's behavior tree in the graph editor
    /// (`behavior_tree.rs`). Starts closed; opening a tree opens it.
    BehaviorTree,
    /// A `.dialogue.json` in the graph editor (`dialogue_editor.rs`, Phase
    /// 77). Starts closed; opening a dialogue opens it.
    Dialogue,
    /// A data table as a grid (`data_table.rs`). Starts closed; opening a
    /// table opens it.
    DataTable,
    /// A material file's values, bases and preview (`material_editor.rs`).
    /// Starts closed; opening a material opens it.
    Material,
    /// Every tag in the world (`tags.rs`). Starts closed.
    Tags,
    /// The Floor Plan panel's tools as a tab (`app/floor_plans.rs`), in
    /// place of the panel over the Scene view. Starts closed; that
    /// panel's Dock button opens it. A tool menu ([`Pane::TOOL_MENUS`]).
    FloorPlan,
    /// The building tools' settings (Move, Resize, Rotate, Transform, Edit
    /// Pivot, Paint, Material, Angular) as a tab, in place of their menu
    /// over the Scene view. A tool menu ([`Pane::TOOL_MENUS`]).
    ToolOptions,
    /// The Sketch menu as a tab (`app/sketches.rs`). A tool menu.
    Sketch,
    /// Physics Drop's Apply and Discard as a tab
    /// (`app/physics_drop.rs`). A tool menu.
    PhysicsDrop,
    /// The Section's settings as a tab (`app/sections.rs`). A tool menu.
    Section,
    /// The picked lane lines' settings as a tab (`app/lane_lines.rs`). A
    /// tool menu.
    LaneLines,
    /// The Roads panel (`app/road_panel.rs`): the kinds of road to draw,
    /// as pictures, and the next road's options. Starts closed; the Draw
    /// Road tool opens it.
    Roads,
    /// The Place panel (`app/place_browser.rs`): every piece that can be
    /// placed, as pictures, by group, with a search box; a click arms one
    /// to place in the Scene. Starts closed; Street kit opens it.
    Place,
    /// The Lines panel (`app/transit_lines.rs`): metro, train and bus
    /// lines, the selected one's stops in order and how often it runs.
    /// Starts closed; Insert ▸ Transit Line and selecting a line open it.
    Lines,
    /// How much the world's floor plans and parts are made of
    /// (`app/quantities.rs`): wall and room areas, the door and window
    /// schedule, stairs, trims and parts. Starts closed.
    Quantities,
    /// The data layers (`layers.rs`, roadmap R16.2). Starts closed.
    Layers,
    /// The project's levels (`levels.rs`, Phase 48). Starts closed.
    Levels,
    /// A cutscene sequence on a timeline (`sequencer.rs`, Phase 51).
    /// Starts closed; opening a sequence opens it.
    Sequencer,
    /// The project's game tests and how they went (`game_tests.rs`,
    /// Phase 53). Starts closed.
    Tests,
    /// The editor's Lua plugins: on, off and their errors (`plugins.rs`,
    /// Phase 54). Starts closed.
    Plugins,
    /// Editing a model's meshes (`model_studio.rs`, Phase 55). Starts
    /// closed; opening a model in it opens it.
    ModelStudio,
    /// Shaping a tree recipe with a live preview (`tree_studio.rs`,
    /// foliage T5b). Starts closed; Edit in Tree Studio and Insert > Nature
    /// open it.
    TreeStudio,
    /// Shaping one rock's or piece of wood's recipe with a live preview
    /// (`debris_studio.rs`). Starts closed; Insert > Nature > Rocks and
    /// wood > Debris Studio opens it.
    DebrisStudio,
    /// One object or model alone, to look at from every side (cohesion
    /// pass CW5, `object_viewer` in `editor-tools`). Starts closed; View on
    /// an Explorer row or an Assets model or prefab opens it.
    ObjectViewer,
    /// The selected particle effect played alone, with its emitters'
    /// module stacks (`effect_editor.rs`, roadmap R17.3). Starts closed.
    Effect,
    /// Character Studio: a character's face (facial animation F6).
    CharacterStudio,
    /// The Depot: **Browse** finds assets from ambientCG, Poly Haven and
    /// Openverse and lists the asset library (`toolbox_panel.rs`);
    /// **Downloaded / Imported** lists every asset downloaded into the
    /// library or imported into the project, by type (`asset_inventory.rs`).
    /// Starts closed; the Assets panel's Depot button and Source menu open
    /// it beside Assets. Saved layouts from before ease-of-use M10 had the
    /// second list as a tab of its own, `Inventory`, which becomes this one.
    #[serde(alias = "Inventory")]
    Toolbox,
    /// The engine's versions: this build, its releases, features, known
    /// issues and what changed between two versions (`version_explorer.rs`).
    /// Starts closed; Help > Version Explorer opens it.
    VersionExplorer,
    /// Collaborate: sharing, joining, who's here, invites and roles
    /// (`app/team_panel.rs`). Starts closed; File > Share with Collaborate
    /// and the title bar chip open it.
    TeamCreate,
    /// The project's shared tasks and who they're assigned to
    /// (`team_board.rs`). Starts closed; Window > Team Board, the
    /// Collaborate panel and Ctrl+K open it.
    TeamBoard,
    /// An open script, stylesheet or block script, by its tab's id
    /// (`ScriptTab::id`).
    Script(u64),
    /// A plugin's dock tab, by its number (`WidgetView::pane`). Not saved:
    /// plugins open their tabs again when they start.
    Plugin(u64),
}

/// One category of closable panels shown as a submenu under `View ▸ Panels`.
#[derive(Clone, Copy, Debug)]
pub struct PaneGroup {
    pub label: &'static str,
    pub icon: &'static str,
    pub panes: &'static [Pane],
}

impl Pane {
    /// The core workspace panels shown directly on the Create tab's Panels group.
    pub const CORE: [Pane; 4] = [
        Pane::Explorer,
        Pane::Properties,
        Pane::Console,
        Pane::Assets,
    ];

    /// Every closable panel organized into tidy categories for the `View` menu
    /// (instead of one long flat list).
    pub const GROUPS: &[PaneGroup] = &[
        PaneGroup {
            label: "Core",
            icon: icons::SQUARES_FOUR,
            panes: &Self::CORE,
        },
        PaneGroup {
            label: "World & Scene",
            icon: icons::GLOBE_HEMISPHERE_WEST,
            panes: &[
                Pane::Terrain,
                Pane::Scatter,
                Pane::Levels,
                Pane::Layers,
                Pane::Tags,
                Pane::Place,
                Pane::Roads,
                Pane::Lines,
                Pane::Quantities,
            ],
        },
        PaneGroup {
            label: "Tool Menus",
            icon: icons::WRENCH,
            panes: Pane::TOOL_MENUS,
        },
        PaneGroup {
            label: "Modeling & Assets",
            icon: icons::CUBE,
            panes: &[
                Pane::ModelStudio,
                Pane::TreeStudio,
                Pane::DebrisStudio,
                Pane::Material,
                Pane::ObjectViewer,
                Pane::Toolbox,
            ],
        },
        PaneGroup {
            label: "Animation & UI",
            icon: icons::FILM_SLATE,
            panes: &[
                Pane::Animation,
                Pane::Sequencer,
                Pane::Effect,
                Pane::CharacterStudio,
                Pane::UiDesigner,
            ],
        },
        PaneGroup {
            label: "Logic & Data",
            icon: icons::BRAIN,
            panes: &[Pane::BehaviorTree, Pane::Dialogue, Pane::DataTable],
        },
        PaneGroup {
            label: "Diagnostics & Team",
            icon: icons::GAUGE,
            panes: &[
                Pane::Profiler,
                Pane::Mixer,
                Pane::AssetCheck,
                Pane::LodInspector,
                Pane::PerformanceAdvisor,
                Pane::Tests,
                Pane::Plugins,
                Pane::TeamCreate,
                Pane::TeamBoard,
                Pane::VersionExplorer,
            ],
        },
        PaneGroup {
            label: "Assistant",
            icon: icons::CHAT_CIRCLE_DOTS,
            panes: &[Pane::Assistant],
        },
    ];

    /// The panels that can be closed and opened again, in menu order.
    pub const CLOSABLE: &[Pane] = &[
        Pane::Explorer,
        Pane::Properties,
        Pane::Console,
        Pane::Assets,
        Pane::Animation,
        Pane::UiDesigner,
        Pane::Terrain,
        Pane::Scatter,
        Pane::Profiler,
        Pane::Mixer,
        Pane::AssetCheck,
        Pane::LodInspector,
        Pane::PerformanceAdvisor,
        Pane::Assistant,
        Pane::BehaviorTree,
        Pane::Dialogue,
        Pane::DataTable,
        Pane::Material,
        Pane::Tags,
        Pane::FloorPlan,
        Pane::ToolOptions,
        Pane::Sketch,
        Pane::PhysicsDrop,
        Pane::Section,
        Pane::LaneLines,
        Pane::Place,
        Pane::Roads,
        Pane::Lines,
        Pane::Quantities,
        Pane::Layers,
        Pane::Levels,
        Pane::Sequencer,
        Pane::Tests,
        Pane::Plugins,
        Pane::ModelStudio,
        Pane::TreeStudio,
        Pane::DebrisStudio,
        Pane::ObjectViewer,
        Pane::Effect,
        Pane::CharacterStudio,
        Pane::Toolbox,
        Pane::VersionExplorer,
        Pane::TeamCreate,
        Pane::TeamBoard,
    ];

    /// The menus drawn over the Scene view while their tool is in use
    /// (`app/tool_panel.rs`): each one floats there or is docked as its tab.
    pub const TOOL_MENUS: &[Pane] = &[
        Pane::ToolOptions,
        Pane::Sketch,
        Pane::FloorPlan,
        Pane::PhysicsDrop,
        Pane::Section,
        Pane::LaneLines,
    ];

    /// One of [`Self::TOOL_MENUS`].
    pub fn is_tool_menu(self) -> bool {
        Self::TOOL_MENUS.contains(&self)
    }

    pub fn label(self) -> &'static str {
        match self {
            Pane::Scene => tr("Scene View"),
            Pane::Welcome => tr("Welcome"),
            Pane::Explorer => tr("Explorer"),
            Pane::Properties => tr("Properties"),
            Pane::Console => tr("Console"),
            Pane::Assets => tr("Assets"),
            Pane::Animation => tr("Animation"),
            Pane::UiDesigner => tr("UI Designer"),
            Pane::Terrain => tr("Terrain"),
            Pane::Scatter => tr("Scatter"),
            Pane::Profiler => tr("Profiler"),
            Pane::Mixer => tr("Mixer"),
            Pane::AssetCheck => tr("Asset Check"),
            Pane::LodInspector => tr("LOD Inspector"),
            Pane::PerformanceAdvisor => tr("Performance Advisor"),
            Pane::Assistant => tr("Assistant"),
            Pane::BehaviorTree => tr("Behavior Tree"),
            Pane::Dialogue => tr("Dialogue"),
            Pane::DataTable => tr("Data Table"),
            Pane::Material => tr("Material"),
            Pane::Tags => tr("Tags"),
            Pane::FloorPlan => tr("Floor Plan"),
            Pane::ToolOptions => tr("Tool Options"),
            Pane::Sketch => tr("Sketch"),
            Pane::PhysicsDrop => tr("Physics Drop"),
            Pane::Section => tr("Section"),
            Pane::LaneLines => tr("Lane Lines"),
            Pane::Roads => tr("Roads"),
            Pane::Place => tr_ctx("panel", "Place"),
            Pane::Lines => tr("Transit"),
            Pane::Quantities => tr("Quantities"),
            Pane::Layers => tr("Layers"),
            Pane::Levels => tr("Levels"),
            Pane::Sequencer => tr("Sequencer"),
            Pane::Tests => tr("Tests"),
            Pane::Plugins => tr("Plugins"),
            Pane::ModelStudio => tr("Model Studio"),
            Pane::TreeStudio => tr("Tree Studio"),
            Pane::DebrisStudio => tr("Debris Studio"),
            Pane::ObjectViewer => tr("Object Viewer"),
            Pane::Effect => tr("Effect"),
            // The face tab; Character Studio is the body workspace.
            Pane::CharacterStudio => tr("Face Studio"),
            Pane::Toolbox => tr("Depot"),
            Pane::VersionExplorer => tr("Version Explorer"),
            Pane::TeamCreate => tr("Collaborate"),
            Pane::TeamBoard => tr("Team Board"),
            Pane::Script(_) => tr("Script"),
            Pane::Plugin(_) => tr("Plugin"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Pane::Scene => icons::CUBE,
            Pane::Welcome => icons::HOUSE,
            Pane::Explorer => icons::TREE_STRUCTURE,
            Pane::Properties => icons::SLIDERS_HORIZONTAL,
            Pane::Console => icons::TERMINAL_WINDOW,
            Pane::Assets => icons::SHAPES,
            Pane::Animation => theme::AnimKind::Animator.icon(),
            Pane::UiDesigner => icons::LAYOUT,
            Pane::Terrain => icons::MOUNTAINS,
            Pane::Scatter => icons::TREE,
            Pane::Profiler => icons::GAUGE,
            Pane::Mixer => icons::FADERS,
            Pane::AssetCheck => icons::LIST,
            Pane::LodInspector => icons::MAGNIFYING_GLASS,
            Pane::PerformanceAdvisor => icons::SPEEDOMETER,
            Pane::Assistant => icons::CHAT_CIRCLE_DOTS,
            Pane::BehaviorTree => icons::BRAIN,
            Pane::Dialogue => icons::CHAT_CIRCLE_TEXT,
            Pane::DataTable => icons::TABLE,
            Pane::Material => icons::SPHERE,
            Pane::Tags => icons::TAG,
            Pane::FloorPlan => icons::BLUEPRINT,
            Pane::ToolOptions => icons::WRENCH,
            Pane::Sketch => icons::PENCIL_RULER,
            Pane::PhysicsDrop => icons::ARROW_LINE_DOWN,
            Pane::Section => icons::SCISSORS,
            Pane::LaneLines => icons::ROAD_HORIZON,
            Pane::Roads => icons::PATH,
            Pane::Place => icons::SHAPES,
            Pane::Lines => icons::TRAIN,
            Pane::Quantities => icons::CALCULATOR,
            Pane::Layers => icons::STACK_SIMPLE,
            Pane::Levels => icons::STACK,
            Pane::Sequencer => icons::FILM_SLATE,
            Pane::Tests => icons::FLASK,
            Pane::Plugins => icons::PUZZLE_PIECE,
            Pane::ModelStudio => icons::POLYGON,
            Pane::TreeStudio => icons::TREE,
            Pane::DebrisStudio => icons::MOUNTAINS,
            Pane::ObjectViewer => icons::CUBE,
            Pane::Effect => icons::SPARKLE,
            Pane::CharacterStudio => icons::USER_FOCUS,
            Pane::Toolbox => icons::TOOLBOX,
            Pane::VersionExplorer => icons::GIT_BRANCH,
            Pane::TeamCreate => icons::USERS_THREE,
            Pane::TeamBoard => icons::KANBAN,
            Pane::Script(_) => icons::CODE,
            Pane::Plugin(_) => icons::PUZZLE_PIECE,
        }
    }

    /// Whether the tab is a document (the Scene, a script or an editor of
    /// one file), the kind the welcome page stands in for. Animation and the
    /// UI Designer follow the selection, like panels, so they aren't.
    pub fn is_document(self) -> bool {
        matches!(
            self,
            Pane::Scene
                | Pane::Script(_)
                | Pane::BehaviorTree
                | Pane::Dialogue
                | Pane::DataTable
                | Pane::Material
                | Pane::Sequencer
                | Pane::ModelStudio
                | Pane::TreeStudio
                | Pane::DebrisStudio
        )
    }

    /// The title shown on the panel's tab.
    pub fn title(self) -> egui::WidgetText {
        egui::RichText::new(theme::with_icon(self.icon(), self.label()))
            .family(theme::medium_family())
            .size(theme::type_scale::BODY - 0.5)
            .into()
    }
}

/// The panels and where they are.
pub struct Layout {
    pub dock: DockState<Pane>,
    /// Panels in OS windows of their own.
    pub windows: Vec<FloatingWindow>,
    /// The last [`FloatingWindow::id`] given out.
    next_window: u64,
    /// Goes up when a tab is torn off mid-drag; part of every dock area's id.
    pub dock_generation: u64,
    /// The script tab used last, which new script tabs open beside.
    last_script: Option<u64>,
    /// Where each panel was last docked in the main window.
    homes: HashMap<Pane, Home>,
    /// True from switching layouts until the scripts come back, which then
    /// go behind the tab the layout puts in front.
    switched: bool,
    /// True from switching layouts until the scripts come back: they come
    /// back in front only when `switched` is false (the Scripting layout).
    replaced: bool,
    /// True while `self.dock` is temporarily swapped out for `DockArea::show_inside`.
    dock_borrowed: bool,
    /// Panes asked to open while `self.dock` was borrowed; opened as soon as
    /// `restore_dock` puts the real dock back.
    pending_open: Vec<Pane>,
    /// Room asked for while `self.dock` was borrowed ([`Self::give_height`]),
    /// given once the queued panes are open.
    pending_room: Vec<(Pane, f32)>,
    /// The panes in the dock while it's borrowed, so [`Self::is_open`]
    /// still finds them as the panes in it are drawn.
    borrowed_panes: Vec<Pane>,
    /// Where each tool menu sits over the Scene view, and which are closed
    /// (`app/tool_panel.rs`). Saved with the layout.
    menus: HashMap<Pane, MenuPlace>,
    /// The right column folded to a strip (`layout/fold.rs`). Saved.
    folded: Option<fold::Folded>,
    /// The folded tab slid out over the Scene.
    slid: Option<Pane>,
    /// A fold or unfold asked for while the dock was drawn.
    pending_fold: Option<bool>,
}

/// Where a tool menu ([`Pane::TOOL_MENUS`]) sits over the Scene view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MenuPlace {
    /// Its top-left corner from the Scene view's, in points, once it has
    /// been moved; until then it opens where its tool puts it.
    #[serde(default)]
    pub offset: Option<[f32; 2]>,
    /// Its width, once it has been resized.
    #[serde(default)]
    pub width: Option<f32>,
    /// Closed with its ×: hidden until its tool starts again or the View
    /// menu shows it.
    #[serde(default)]
    pub closed: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            dock: default_dock(),
            windows: Vec::new(),
            next_window: 0,
            dock_generation: 0,
            last_script: None,
            homes: HashMap::new(),
            switched: false,
            replaced: false,
            dock_borrowed: false,
            pending_open: Vec::new(),
            pending_room: Vec::new(),
            borrowed_panes: Vec::new(),
            menus: HashMap::new(),
            folded: None,
            slid: None,
            pending_fold: None,
        }
    }
}

impl Layout {
    /// Takes `self.dock` out while `DockArea` draws it so panels can borrow
    /// `EditorApp`. Any `open` calls made during drawing are queued and
    /// applied by [`restore_dock`](Self::restore_dock).
    pub fn take_dock(&mut self) -> DockState<Pane> {
        self.dock_borrowed = true;
        self.borrowed_panes = self.dock.iter_all_tabs().map(|(_, pane)| *pane).collect();
        std::mem::replace(&mut self.dock, DockState::new(Vec::new()))
    }

    /// Puts `dock` back after `DockArea` finishes drawing and applies any
    /// queued [`open`](Self::open) calls. Returns true if any pane was opened.
    pub fn restore_dock(&mut self, dock: DockState<Pane>) -> bool {
        self.dock = dock;
        self.dock_borrowed = false;
        self.borrowed_panes.clear();
        let queued = std::mem::take(&mut self.pending_open);
        let opened = !queued.is_empty();
        for pane in queued {
            self.open(pane);
        }
        for (pane, share) in std::mem::take(&mut self.pending_room) {
            self.give_height(pane, share);
        }
        match self.pending_fold.take() {
            Some(true) => return self.fold() || opened,
            Some(false) => {
                self.unfold();
                return true;
            }
            None => {}
        }
        opened
    }
    /// True if `pane` is open anywhere, docked or floating.
    /// While the dock is drawn (taken out, see [`Self::take_dock`]), the
    /// panes it holds count as open.
    pub fn is_open(&self, pane: Pane) -> bool {
        self.is_folded_pane(pane)
            || self.dock.find_tab(&pane).is_some()
            || (self.dock_borrowed && self.borrowed_panes.contains(&pane))
            || self.windows.iter().any(|window| window.holds(pane))
    }

    /// Where the tool menu `pane` sits over the Scene view.
    pub fn menu_place(&self, pane: Pane) -> MenuPlace {
        self.menus.get(&pane).copied().unwrap_or_default()
    }

    pub fn menu_place_mut(&mut self, pane: Pane) -> &mut MenuPlace {
        self.menus.entry(pane).or_default()
    }

    /// Whether the tool menu `pane` is shown while its tool is in use:
    /// docked as its tab, or over the Scene view and not closed.
    pub fn menu_shown(&self, pane: Pane) -> bool {
        self.is_open(pane) || !self.menu_place(pane).closed
    }

    /// The View menu's switch for a tool menu: hides it (closing its tab
    /// if it's docked), or shows it again where it was last put.
    pub fn toggle_menu(&mut self, pane: Pane) {
        if self.menu_shown(pane) {
            if self.is_open(pane) {
                self.toggle(pane);
            }
            self.menu_place_mut(pane).closed = true;
        } else {
            self.menu_place_mut(pane).closed = false;
        }
    }

    /// Docks `pane` as a tab in the main window's panel under `at` (a
    /// screen point), unless that's a document's place (the Scene view's,
    /// a script's): then no panel is there, and it returns false.
    pub fn dock_at(&mut self, pane: Pane, at: egui::Pos2) -> bool {
        let Some(node) = self.panel_at(at) else {
            return false;
        };
        if self.is_open(pane) {
            self.toggle(pane);
        }
        let tree = self.dock.main_surface_mut();
        tree.set_focused_node(node);
        tree.push_to_focused_leaf(pane);
        true
    }

    /// The main window's panel (not the documents' place) under `at`.
    pub fn panel_at(&self, at: egui::Pos2) -> Option<NodeIndex> {
        self.dock
            .iter_leaves()
            .filter(|(path, _)| path.surface == egui_dock::SurfaceIndex::main())
            .find(|(_, leaf)| {
                leaf.rect.contains(at)
                    && !leaf
                        .tabs
                        .iter()
                        .any(|pane| pane.is_document() || *pane == Pane::Welcome)
            })
            .map(|(path, _)| path.node)
    }

    /// The rectangle of the panel [`Self::panel_at`] finds.
    pub fn panel_rect_at(&self, at: egui::Pos2) -> Option<egui::Rect> {
        let node = self.panel_at(at)?;
        self.dock
            .iter_leaves()
            .find(|(path, _)| path.surface == egui_dock::SurfaceIndex::main() && path.node == node)
            .map(|(_, leaf)| leaf.rect)
    }

    /// Opens `pane` if it's closed, or closes it if it's open. The Scene
    /// and the welcome page aren't toggled: the Scene closes from its tab.
    pub fn toggle(&mut self, pane: Pane) {
        if matches!(pane, Pane::Scene | Pane::Welcome) {
            return;
        }
        if self.close_folded(pane) {
            return;
        }
        if let Some(found) = self.dock.find_tab(&pane) {
            self.dock.remove_tab(found);
        } else if let Some(window) = self.windows.iter_mut().find(|w| w.holds(pane)) {
            if let Some(found) = window.dock.find_tab(&pane) {
                window.dock.remove_tab(found);
            }
            self.drop_empty_windows();
        } else {
            self.open(pane);
        }
    }

    /// Gives docked `pane` at least `share` of the height it splits with
    /// the panel above or below it (the Place panel over the Terrain Studio
    /// in Properties: by default it had only a sliver of its tiles' tops).
    /// Nothing when it isn't docked in the main window or isn't stacked
    /// with another panel.
    pub fn give_height(&mut self, pane: Pane, share: f32) {
        if self.dock_borrowed {
            self.pending_room.push((pane, share));
            return;
        }
        let Some((node, _)) = self.dock.find_main_surface_tab(&pane) else {
            return;
        };
        let Some(parent) = node.parent() else {
            return;
        };
        let top = node.is_left();
        if let egui_dock::Node::Vertical(split) = &mut self.dock.main_surface_mut()[parent] {
            split.fraction = if top {
                split.fraction.max(share)
            } else {
                split.fraction.min(1.0 - share)
            };
        }
    }

    /// Shows `pane`: makes it the active tab where it is, or opens it where
    /// it starts out (next to a panel that shares its place by default).
    pub fn open(&mut self, pane: Pane) {
        // Folded down the right: it slides out over the Scene.
        if self.open_folded(pane) {
            return;
        }
        if self.dock_borrowed {
            if !self.pending_open.contains(&pane) {
                self.pending_open.push(pane);
            }
            return;
        }
        if let Some(found) = self.dock.find_tab(&pane) {
            // Fails only for a tab that isn't there, and this one was just found.
            let _ = self.dock.set_active_tab(found);
            let leaf = egui_dock::NodePath::new(found.surface, found.node);
            // A document shown is the one in use: Ctrl+Z is its own
            // (`app/undo_target.rs`).
            if pane.is_document() {
                self.dock.set_focused_node_and_surface(leaf);
            }
            // A collapsed panel opens to show it.
            dock_chrome::expand(&mut self.dock, leaf);
            return;
        }
        if let Some(window) = self.windows.iter_mut().find(|w| w.holds(pane)) {
            if let Some(found) = window.dock.find_tab(&pane) {
                let _ = window.dock.set_active_tab(found);
                if pane.is_document() {
                    window
                        .dock
                        .set_focused_node_and_surface(egui_dock::NodePath::new(
                            found.surface,
                            found.node,
                        ));
                }
                dock_chrome::expand(
                    &mut window.dock,
                    egui_dock::NodePath::new(found.surface, found.node),
                );
            }
            window.focus = true;
            return;
        }
        if pane == Pane::Scene
            && let Some(found) = self.dock.find_tab(&Pane::Welcome)
        {
            for (_, tab) in self.dock.iter_all_tabs_mut() {
                if *tab == Pane::Welcome {
                    *tab = Pane::Scene;
                }
            }
            let _ = self.dock.set_active_tab(found);
            dock_chrome::expand(
                &mut self.dock,
                egui_dock::NodePath::new(found.surface, found.node),
            );
            return;
        }
        let neighbor = neighbor_of(pane);
        let beside = match neighbor {
            Some(Pane::Scene) => self.documents_place(),
            Some(neighbor) => self
                .dock
                .find_main_surface_tab(&neighbor)
                .map(|(node, _)| node),
            None => None,
        };
        // A document opened is the one in use: Ctrl+Z is its own
        // (`app/undo_target.rs`).
        if pane.is_document()
            && let Some(node) = beside
        {
            self.dock
                .set_focused_node_and_surface(egui_dock::NodePath::new(
                    egui_dock::SurfaceIndex::main(),
                    node,
                ));
        }
        let scene = self.documents_place();
        let tree = self.dock.main_surface_mut();
        match (pane, beside) {
            (_, Some(node)) => {
                tree.set_focused_node(node);
                tree.push_to_focused_leaf(pane);
            }
            // Its neighbor is closed too: split it off the Scene's side.
            (
                Pane::Explorer
                | Pane::Properties
                | Pane::Terrain
                | Pane::Scatter
                | Pane::Tags
                | Pane::FloorPlan
                | Pane::ToolOptions
                | Pane::Sketch
                | Pane::PhysicsDrop
                | Pane::Section
                | Pane::LaneLines
                | Pane::Place
                | Pane::Roads
                | Pane::Lines
                | Pane::Quantities
                | Pane::Layers
                | Pane::Levels
                | Pane::Plugins
                | Pane::VersionExplorer
                | Pane::TeamCreate
                | Pane::Plugin(_),
                None,
            ) => {
                tree.split_right(NodeIndex::root(), 0.78, vec![pane]);
            }
            // Under the Scene, the height of the old Console row, so the
            // panels down the right keep their height.
            (
                Pane::Console
                | Pane::Assets
                | Pane::Toolbox
                | Pane::Profiler
                | Pane::PerformanceAdvisor
                | Pane::Mixer
                | Pane::AssetCheck
                | Pane::Tests,
                None,
            ) if scene.is_some() => {
                if let Some(scene) = scene {
                    tree.split_below(scene, 0.8, vec![pane]);
                }
            }
            _ => {
                tree.split_below(NodeIndex::root(), 0.78, vec![pane]);
            }
        }
    }

    /// Makes the script tabs match the open scripts: `open` lists their ids,
    /// `focus` is one to bring to the front, and `active` the one used last.
    ///
    /// A new tab opens beside the script tab used last (wherever it was
    /// dragged), or else beside the Scene. Tabs are added before closed
    /// ones are removed, so a script that switches between Code and Blocks
    /// keeps its place.
    ///
    /// Only `focus` comes to the front. A tab opened in the background
    /// (a stylesheet a UI Designer edit wrote to) goes behind the tab in
    /// front of it, so editing never pops the code open over the designer.
    /// After a layout switch, the scripts coming back go behind too, unless
    /// the layout is Scripting.
    pub fn sync_scripts(&mut self, open: &[u64], focus: Option<u64>, active: Option<u64>) {
        let replaced = std::mem::take(&mut self.replaced);
        for &id in open {
            let pane = Pane::Script(id);
            if self.is_open(pane) {
                continue;
            }
            let behind = if replaced {
                self.switched
            } else {
                focus != Some(id)
            };
            // Beside the last script when that one is in a window of its own.
            if let Some(window) = self.last_script.and_then(|last| {
                self.windows
                    .iter_mut()
                    .find(|w| w.holds(Pane::Script(last)))
            }) {
                push_tab(&mut window.dock, pane, behind, |dock| {
                    dock.push_to_first_leaf(pane);
                });
                continue;
            }
            let beside = self
                .last_script
                .and_then(|last| self.dock.find_tab(&Pane::Script(last)))
                .or_else(|| self.dock.find_tab(&Pane::Scene))
                .or_else(|| self.dock.find_tab(&Pane::Welcome));
            push_tab(&mut self.dock, pane, behind, |dock| match beside {
                Some(egui_dock::TabPath { surface, node, .. }) => {
                    dock.set_focused_node_and_surface(egui_dock::NodePath::new(surface, node));
                    dock.push_to_focused_leaf(pane);
                }
                None => dock.push_to_first_leaf(pane),
            });
        }
        let keep = |pane: &mut Pane| !matches!(pane, Pane::Script(id) if !open.contains(id));
        self.dock.retain_tabs(keep);
        for window in &mut self.windows {
            window.dock.retain_tabs(keep);
        }
        self.drop_empty_windows();
        if let Some(id) = focus {
            let pane = Pane::Script(id);
            if let Some(found) = self.dock.find_tab(&pane) {
                let egui_dock::TabPath { surface, node, .. } = found;
                let _ = self.dock.set_active_tab(found);
                self.dock
                    .set_focused_node_and_surface(egui_dock::NodePath::new(surface, node));
            } else if self.is_open(pane) {
                self.open(pane);
            }
        }
        if let Some(id) = active.filter(|id| open.contains(id)) {
            self.last_script = Some(id);
        }
        self.switched = false;
    }

    /// Where documents open in the main window: beside the Scene, or the
    /// welcome page standing in for it, or else any open document.
    fn documents_place(&self) -> Option<NodeIndex> {
        let tree = self.dock.main_surface();
        [Pane::Scene, Pane::Welcome]
            .iter()
            .find_map(|pane| tree.find_tab(pane))
            .or_else(|| tree.find_tab_from(|pane| pane.is_document()))
            .map(|(node, _)| node)
    }

    /// Closes the Scene, leaving the welcome page in its place if no other
    /// document is open (see [`keep_a_document`](Self::keep_a_document)).
    pub fn close_scene(&mut self) {
        for (_, pane) in self.dock.iter_all_tabs_mut() {
            if *pane == Pane::Scene {
                *pane = Pane::Welcome;
            }
        }
        self.keep_a_document();
        if let Some(found) = self.dock.find_tab(&Pane::Welcome) {
            let _ = self.dock.set_active_tab(found);
        }
    }

    /// Shows the welcome page where the documents go while no document tab
    /// is open, and takes it away once one is. Called each frame after the
    /// script tabs are synced.
    pub fn keep_a_document(&mut self) {
        let documents = self
            .dock
            .iter_all_tabs()
            .any(|(_, pane)| pane.is_document())
            || self.windows.iter().any(|window| {
                window
                    .dock
                    .iter_all_tabs()
                    .any(|(_, pane)| pane.is_document())
            });
        let welcome = self.dock.find_tab(&Pane::Welcome);
        match (documents, welcome) {
            (true, Some(found)) => {
                // `remove_tab` updates the leaf's active tab index, whereas
                // `retain_tabs` can leave `active` pointing past the end of
                // the remaining tabs (causing a blank pane until clicked).
                self.dock.remove_tab(found);
                // Clean up any stray duplicates just in case.
                while let Some(extra) = self.dock.find_tab(&Pane::Welcome) {
                    self.dock.remove_tab(extra);
                }
            }
            (false, None) => {
                // The biggest place in the main window, as it was last drawn.
                let biggest = self
                    .dock
                    .main_surface()
                    .iter()
                    .enumerate()
                    .filter_map(|(index, node)| match node {
                        egui_dock::Node::Leaf(leaf) => Some((index, leaf.rect.area())),
                        _ => None,
                    })
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(index, _)| NodeIndex(index));
                let tree = self.dock.main_surface_mut();
                match biggest {
                    Some(node) => {
                        tree.set_focused_node(node);
                        tree.push_to_focused_leaf(Pane::Welcome);
                    }
                    None => tree.push_to_first_leaf(Pane::Welcome),
                }
            }
            _ => {}
        }
    }

    /// Makes the plugin dock tabs match `open`, the plugin widgets that
    /// show: new ones open beside Properties, and the rest close.
    pub fn sync_plugins(&mut self, open: &[u64]) {
        for &id in open {
            if !self.is_open(Pane::Plugin(id)) {
                self.open(Pane::Plugin(id));
            }
        }
        let keep = |pane: &mut Pane| !matches!(pane, Pane::Plugin(id) if !open.contains(id));
        self.dock.retain_tabs(keep);
        for window in &mut self.windows {
            window.dock.retain_tabs(keep);
        }
        self.drop_empty_windows();
    }

    /// Puts every panel back where it starts. Open scripts come back beside
    /// the Scene.
    pub fn reset(&mut self) {
        self.folded = None;
        self.slid = None;
        self.dock = default_dock();
        self.windows.clear();
        self.last_script = None;
        self.homes.clear();
    }

    /// The layout as text, for eframe's storage. Code tabs are left out:
    /// scripts aren't reopened between runs.
    pub fn to_text(&self) -> String {
        let keep = |pane: &Pane| !matches!(pane, Pane::Script(_) | Pane::Plugin(_));
        serde_json::to_string(&SavedLayout {
            dock: self.dock.filter_tabs(keep),
            windows: self.saved_windows(keep),
            homes: self
                .homes
                .iter()
                .filter(|(pane, _)| keep(pane))
                .map(|(pane, home)| (*pane, home.clone()))
                .collect(),
            menus: self
                .menus
                .iter()
                .map(|(pane, place)| (*pane, *place))
                .collect(),
            folded: self.folded.as_ref().map(|folded| fold::Folded {
                before: folded.before.filter_tabs(keep),
                panes: folded.panes.iter().copied().filter(keep).collect(),
            }),
        })
        .unwrap_or_default()
    }

    /// A layout saved by [`to_text`](Self::to_text), or by a version from
    /// before panels had windows (then the text is just the dock). A damaged
    /// one, or one with neither the Scene nor the welcome page, gives the
    /// starting layout.
    pub fn from_text(text: &str) -> Self {
        let saved = serde_json::from_str::<serde_json::Value>(text)
            .ok()
            .and_then(|mut json| {
                // Panels not drawn yet have infinite rectangles, which JSON
                // saves as null. egui_dock works every rectangle out again
                // each frame, so any number will do.
                zero_nulls(&mut json);
                if json.get("windows").is_some() {
                    serde_json::from_value::<SavedLayout>(json).ok()
                } else {
                    let dock = serde_json::from_value::<DockState<Pane>>(json).ok()?;
                    Some(SavedLayout {
                        dock,
                        windows: Vec::new(),
                        homes: Vec::new(),
                        menus: Vec::new(),
                        folded: None,
                    })
                }
            })
            .filter(|saved| {
                [Pane::Scene, Pane::Welcome]
                    .iter()
                    .any(|pane| saved.dock.find_main_surface_tab(pane).is_some())
            })
            .map(|mut saved| {
                // The Animation and Animator tabs of older layouts both
                // load as Animation, and the Depot and Downloaded / Imported
                // Assets tabs both as the Depot; keep the first of each.
                let mut seen = Vec::new();
                saved.dock.retain_tabs(|pane| {
                    if !matches!(pane, Pane::Animation | Pane::Toolbox) {
                        return true;
                    }
                    if seen.contains(pane) {
                        return false;
                    }
                    seen.push(*pane);
                    true
                });
                saved
            });
        let mut layout = Self::default();
        if let Some(saved) = saved {
            // A saved layout loads as it was left, the old starting layout
            // too: the simple layout is offered once instead
            // (`app/layouts.rs`, `offer_simple_layout`).
            layout.dock = saved.dock;
            for window in saved.windows {
                layout.restore_window(window);
            }
            layout.homes = saved.homes.into_iter().collect();
            layout.menus = saved.menus.into_iter().collect();
            layout.folded = saved.folded.filter(|folded| !folded.panes.is_empty());
        }
        layout
    }
}

/// The panel `pane` opens beside when it isn't open: the Scene for the
/// documents, Properties for the panels down the right, and so on.
fn neighbor_of(pane: Pane) -> Option<Pane> {
    match pane {
        // Where the documents go (see `documents_place`).
        Pane::Scene | Pane::Welcome => Some(Pane::Scene),
        Pane::Explorer => Some(Pane::Properties),
        Pane::Properties => Some(Pane::Explorer),
        // A tab beside the Explorer, down the left: the pieces beside
        // the place they go.
        Pane::Place => Some(Pane::Explorer),
        Pane::Console | Pane::Toolbox => Some(Pane::Assets),
        Pane::Assets
        | Pane::Profiler
        | Pane::PerformanceAdvisor
        | Pane::Mixer
        | Pane::AssetCheck
        | Pane::Tests => Some(Pane::Console),
        // A tab beside the Scene, with room for a preview and a graph.
        Pane::Animation
        | Pane::UiDesigner
        | Pane::BehaviorTree
        | Pane::Dialogue
        | Pane::DataTable
        | Pane::Material
        | Pane::Sequencer
        | Pane::ModelStudio
        | Pane::TreeStudio
        | Pane::DebrisStudio
        | Pane::ObjectViewer
        | Pane::Effect
        | Pane::CharacterStudio
        | Pane::TeamBoard => Some(Pane::Scene),
        // A tab beside Properties, down the right.
        Pane::Terrain
        | Pane::Scatter
        | Pane::Tags
        | Pane::FloorPlan
        | Pane::ToolOptions
        | Pane::Sketch
        | Pane::PhysicsDrop
        | Pane::Section
        | Pane::LaneLines
        | Pane::Roads
        | Pane::Lines
        | Pane::Quantities
        | Pane::Layers
        | Pane::Levels
        | Pane::Plugins
        | Pane::LodInspector
        | Pane::VersionExplorer
        | Pane::TeamCreate
        | Pane::Assistant
        | Pane::Plugin(_) => Some(Pane::Properties),
        Pane::Script(_) => Some(Pane::Scene),
    }
}

/// How the panels are written to eframe's storage.
#[derive(Serialize, Deserialize)]
struct SavedLayout {
    dock: DockState<Pane>,
    windows: Vec<SavedWindow>,
    /// A list, as a JSON object's keys could only be strings.
    #[serde(default)]
    homes: Vec<(Pane, Home)>,
    /// Where the tool menus sit over the Scene view.
    #[serde(default)]
    menus: Vec<(Pane, MenuPlace)>,
    /// The right column, while it's folded.
    #[serde(default)]
    folded: Option<fold::Folded>,
}

/// Replaces null rectangle corners (`"x": null`, `"y": null`) in `json`
/// with 0. Other nulls are empty options and stay.
fn zero_nulls(json: &mut serde_json::Value) {
    match json {
        serde_json::Value::Array(items) => items.iter_mut().for_each(zero_nulls),
        serde_json::Value::Object(fields) => {
            for (name, value) in fields.iter_mut() {
                if value.is_null() && (name == "x" || name == "y") {
                    *value = serde_json::Value::from(0.0);
                } else {
                    zero_nulls(value);
                }
            }
        }
        _ => {}
    }
}

/// The starting layout: the Scene alone in the middle, and the Explorer
/// with Properties under it down the right (Paul 2026-12-29: the editor
/// "looks like an infinite switchboard"). Everything else opens when it's
/// asked for: the Console from the status bar's Console chip or a message
/// there, Assets, Animation, the UI Designer and the Terrain Studio from
/// their ribbon buttons or View > Panels.
fn default_dock() -> DockState<Pane> {
    let mut dock = DockState::new(vec![Pane::Scene]);
    let tree = dock.main_surface_mut();
    let [_, explorer] = tree.split_right(NodeIndex::root(), 0.78, vec![Pane::Explorer]);
    // Properties the taller (coordinator 2026-12-29: its filter box and
    // position rows were cut off in the lower half once something was
    // selected).
    tree.split_below(explorer, 0.35, vec![Pane::Properties]);
    dock
}

/// The starting layout before 2026-12-29 (the Scene, Animation and UI
/// Designer; Console, Assets and Profiler; Explorer; Properties and
/// Terrain): what an editor that never changed its layout has saved, and a
/// busy layout for tests of docking, floating and collapsing panels.
#[cfg(test)]
pub(crate) fn busy_dock() -> DockState<Pane> {
    let mut dock = DockState::new(vec![Pane::Scene, Pane::Animation, Pane::UiDesigner]);
    let tree = dock.main_surface_mut();
    let [scene, explorer] = tree.split_right(NodeIndex::root(), 0.78, vec![Pane::Explorer]);
    tree.split_below(explorer, 0.45, vec![Pane::Properties, Pane::Terrain]);
    tree.split_below(
        scene,
        0.8,
        vec![Pane::Console, Pane::Assets, Pane::Profiler],
    );
    dock
}

#[cfg(test)]
impl Layout {
    /// The default layout with the old starting panels open (`busy_dock`).
    pub(crate) fn busy() -> Self {
        Self {
            dock: busy_dock(),
            ..Self::default()
        }
    }
}

/// The docking area's look, from the theme's tokens: quiet tab bars on the
/// app background, the active tab joined to its panel, thin dividers that
/// light up in the accent when hovered or dragged, and a minimum panel size.
pub fn style(
    style: &egui::Style,
    palette: &theme::Palette,
    pixels_per_point: f32,
) -> egui_dock::Style {
    let mut dock = egui_dock::Style::from_egui(style);
    let radius = egui::CornerRadius::same(theme::radius::NONE);
    dock.dock_area_padding = None;
    dock.main_surface_border_stroke = egui::Stroke::NONE;

    dock.tab_bar.bg_fill = palette.app_bg;
    dock.tab_bar.height = TAB_BAR_HEIGHT;
    dock.tab_bar.hline_color = palette.border;
    dock.tab_bar.corner_radius = egui::CornerRadius::same(theme::radius::NONE);

    let tab = |bg_fill, text_color, outline_color| egui_dock::TabInteractionStyle {
        bg_fill,
        text_color,
        outline_color,
        corner_radius: radius,
    };
    // The active tab shares its panel's colour, so it reads as part of it.
    dock.tab.active = tab(palette.panel, palette.text, palette.border);
    dock.tab.focused = tab(palette.panel, palette.text_strong, palette.border);
    dock.tab.inactive = tab(
        palette.app_bg,
        palette.text_weak,
        egui::Color32::TRANSPARENT,
    );
    dock.tab.hovered = tab(
        palette.control,
        palette.text_strong,
        egui::Color32::TRANSPARENT,
    );
    dock.tab.active_with_kb_focus = tab(palette.panel, palette.text_strong, palette.accent);
    dock.tab.focused_with_kb_focus = tab(palette.panel, palette.text_strong, palette.accent);
    dock.tab.inactive_with_kb_focus = tab(palette.app_bg, palette.text_strong, palette.accent);
    dock.tab.hline_below_active_tab_name = false;
    dock.tab.spacing = 0.0;
    dock.tab.minimum_width = Some(72.0);
    dock.tab.tab_body.bg_fill = palette.panel;
    dock.tab.tab_body.stroke = egui::Stroke::NONE;
    dock.tab.tab_body.corner_radius = egui::CornerRadius::same(theme::radius::NONE);
    dock.tab.tab_body.inner_margin = egui::Margin::symmetric(8, 6);

    dock.buttons.close_tab_color = palette.text_muted;
    dock.buttons.close_tab_active_color = palette.text_strong;
    dock.buttons.close_tab_bg_fill = palette.control_hover;
    dock.buttons.add_tab_bg_fill = palette.control_hover;

    // A hairline divider in the border colour, one pixel wide at any scale;
    // the accent shows where it can be dragged. Panels can't be squeezed
    // below `extra` points.
    dock.separator.width = 1.0 / pixels_per_point.max(1.0);
    dock.separator.extra_interact_width = 6.0;
    dock.separator.extra = 140.0;
    dock.separator.color_idle = palette.border;
    dock.separator.color_hovered = palette.accent;
    dock.separator.color_dragged = palette.accent;

    dock.overlay.selection_color = palette.accent.gamma_multiply(0.25);
    dock.overlay.button_color = palette.elevated;
    dock.overlay.button_border_stroke = egui::Stroke::new(1.0_f32, palette.border_strong);
    dock.overlay.hovered_leaf_highlight.color = palette.accent.gamma_multiply(0.08);
    dock.overlay.hovered_leaf_highlight.stroke = egui::Stroke::new(1.0_f32, palette.accent);
    dock.overlay.hovered_leaf_highlight.corner_radius =
        egui::CornerRadius::same(theme::radius::NONE);
    dock
}

/// Adds `pane` with `push`, which makes it the front tab of the leaf it
/// joins (egui_dock always does). With `behind`, the tab that was in front
/// there stays in front, and `pane` waits behind it.
fn push_tab(
    dock: &mut DockState<Pane>,
    pane: Pane,
    behind: bool,
    push: impl FnOnce(&mut DockState<Pane>),
) {
    let fronts: Vec<_> = dock
        .iter_leaves()
        .map(|(path, leaf)| (path, leaf.active))
        .collect();
    push(dock);
    if !behind {
        return;
    }
    let Some(added) = dock.find_tab(&pane) else {
        return;
    };
    let node = added.node_path();
    if let Some(&(_, front)) = fronts.iter().find(|(path, _)| *path == node) {
        let _ = dock.set_active_tab(egui_dock::TabPath::new(node.surface, node.node, front));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pane asks what's open while the dock is drawn (taken out): the
    /// panes in it still count, or the Sequencer's preview would switch
    /// itself off whenever its tab is docked beside the Scene view.
    #[test]
    fn docked_panes_count_as_open_while_the_dock_is_drawn() {
        let mut layout = Layout::default();
        layout.open(Pane::Sequencer);
        assert!(layout.is_open(Pane::Sequencer));
        let dock = layout.take_dock();
        assert!(layout.is_open(Pane::Sequencer));
        assert!(layout.is_open(Pane::Scene));
        layout.restore_dock(dock);
        assert!(layout.is_open(Pane::Sequencer));
        layout.toggle(Pane::Sequencer);
        let dock = layout.take_dock();
        assert!(!layout.is_open(Pane::Sequencer));
        layout.restore_dock(dock);
    }

    /// The Place panel opened over Properties (the Terrain Studio's
    /// "Plant a tree or bush") gets the room it's given, also when asked
    /// while the dock is drawn, and never less than it had.
    #[test]
    fn a_panel_given_height_gets_that_share_of_its_column() {
        let share = |layout: &Layout| {
            let (node, _) = layout.dock.find_main_surface_tab(&Pane::Place).unwrap();
            match &layout.dock.main_surface()[node.parent().unwrap()] {
                egui_dock::Node::Vertical(split) => (split.fraction, node.is_left()),
                _ => panic!("not stacked"),
            }
        };
        let mut layout = Layout::default();
        layout.open(Pane::Place);
        let (before, top) = share(&layout);
        assert!(top && before < 0.5, "over Properties, small: {before}");
        let dock = layout.take_dock();
        layout.give_height(Pane::Place, 0.6);
        layout.restore_dock(dock);
        assert!((share(&layout).0 - 0.6).abs() < 1e-6);
        layout.give_height(Pane::Place, 0.3);
        assert!((share(&layout).0 - 0.6).abs() < 1e-6, "kept its room");
    }

    /// A new editor opens on the Scene alone, with the Explorer and
    /// Properties beside it; every other panel starts closed.
    #[test]
    fn only_the_scene_explorer_and_properties_start_open() {
        let layout = Layout::default();
        for pane in Pane::CLOSABLE.iter().copied().chain([Pane::Scene]) {
            let open = matches!(pane, Pane::Scene | Pane::Explorer | Pane::Properties);
            assert_eq!(layout.is_open(pane), open, "{pane:?}");
        }
        let scene = leaf_of(&layout, Pane::Scene);
        let tabs = layout
            .dock
            .iter_leaves()
            .find(|(_, leaf)| leaf.tabs.contains(&Pane::Scene))
            .map(|(_, leaf)| leaf.tabs.clone());
        assert_eq!(
            tabs,
            Some(vec![Pane::Scene]),
            "the Scene is its leaf's only tab"
        );
        assert_ne!(scene, leaf_of(&layout, Pane::Explorer));
    }

    /// A saved layout, the old starting layout too, loads as it was: the
    /// simple one is only offered (`app/layouts.rs`).
    #[test]
    fn a_saved_old_starting_layout_loads_as_it_was() {
        let saved = Layout::busy().to_text();
        let loaded = Layout::from_text(&saved);
        assert!(loaded.is_open(Pane::Console));
        assert!(loaded.is_open(Pane::Animation));
        assert!(!loaded.is_preset(Preset::Default));
        assert!(Layout::default().is_preset(Preset::Default));
    }

    /// The Console (from its status bar chip) opens as a strip under the
    /// Scene, not beside the Explorer.
    #[test]
    fn the_console_opens_under_the_scene() {
        let mut layout = Layout::default();
        layout.open(Pane::Console);
        let console = leaf_of(&layout, Pane::Console);
        assert_ne!(console, leaf_of(&layout, Pane::Scene));
        assert_ne!(console, leaf_of(&layout, Pane::Explorer));
        assert_ne!(console, leaf_of(&layout, Pane::Properties));
        // Split below the node the Scene was in: they share a parent.
        let (_, scene) = leaf_of(&layout, Pane::Scene);
        assert_eq!(console.1.parent(), scene.parent());
        // Toggling again closes it.
        layout.toggle(Pane::Console);
        assert!(!layout.is_open(Pane::Console));
    }

    #[test]
    fn closed_panels_open_again_and_the_scene_does_not_toggle() {
        let mut layout = Layout::default();
        for &pane in Pane::CLOSABLE {
            if layout.is_open(pane) {
                layout.toggle(pane);
            }
            assert!(!layout.is_open(pane), "{pane:?}");
        }
        layout.toggle(Pane::Scene);
        assert!(layout.is_open(Pane::Scene));
        for &pane in Pane::CLOSABLE {
            layout.toggle(pane);
            assert!(layout.is_open(pane), "{pane:?}");
        }
    }

    #[test]
    fn the_layout_survives_saving_and_bad_text_gives_the_default() {
        let mut layout = Layout::default();
        layout.open(Pane::Console);
        let reloaded = Layout::from_text(&layout.to_text());
        assert!(!reloaded.is_open(Pane::Assets));
        assert!(reloaded.is_open(Pane::Console));
        // A layout saved when the Console was called Output.
        let old = layout.to_text().replace("\"Console\"", "\"Output\"");
        assert!(old.contains("\"Output\""));
        assert!(Layout::from_text(&old).is_open(Pane::Console));
        let bad = Layout::from_text("not json");
        assert!(bad.is_open(Pane::Scene) && !bad.is_open(Pane::Console));
    }

    #[test]
    fn a_layout_with_the_old_animator_tab_keeps_one_animation_tab() {
        let mut dock = busy_dock();
        // Arranged a little, so it isn't loaded as the new starting layout.
        let terrain = dock.find_tab(&Pane::Terrain).unwrap();
        dock.remove_tab(terrain);
        let egui_dock::TabPath { surface, node, .. } = dock.find_tab(&Pane::Animation).unwrap();
        dock.set_focused_node_and_surface(egui_dock::NodePath::new(surface, node));
        dock.push_to_focused_leaf(Pane::Console);
        // Saved before v3 Phase 8: the second tab was the Animator.
        let text = serde_json::to_string(&dock)
            .unwrap()
            .replacen("\"Console\"", "\"Animator\"", 1);
        let reloaded = Layout::from_text(&text);
        let mut count = 0;
        for (_, pane) in reloaded.dock.iter_all_tabs() {
            if *pane == Pane::Animation {
                count += 1;
            }
        }
        assert_eq!(count, 1);
        assert!(reloaded.is_open(Pane::Console));
    }

    /// The leaf (surface and node) a panel is in.
    fn leaf_of(layout: &Layout, pane: Pane) -> (egui_dock::SurfaceIndex, NodeIndex) {
        let egui_dock::TabPath { surface, node, .. } = layout.dock.find_tab(&pane).unwrap();
        (surface, node)
    }

    #[test]
    fn script_tabs_follow_the_open_scripts_and_open_beside_the_last_one() {
        let mut layout = Layout::default();
        layout.sync_scripts(&[0], Some(0), Some(0));
        assert_eq!(
            leaf_of(&layout, Pane::Script(0)),
            leaf_of(&layout, Pane::Scene)
        );

        // Dragged off beside the Explorer, the next script joins it there.
        let found = layout.dock.find_tab(&Pane::Script(0)).unwrap();
        layout.dock.remove_tab(found);
        let explorer = leaf_of(&layout, Pane::Explorer);
        layout
            .dock
            .set_focused_node_and_surface(egui_dock::NodePath::new(explorer.0, explorer.1));
        layout.dock.push_to_focused_leaf(Pane::Script(0));
        layout.sync_scripts(&[0, 1], Some(1), Some(1));
        assert_eq!(leaf_of(&layout, Pane::Script(1)), explorer);

        // Closed scripts lose their tabs, and they're never saved.
        assert!(!layout.to_text().contains("Script"));
        layout.sync_scripts(&[1], None, Some(1));
        assert!(!layout.is_open(Pane::Script(0)));
        assert!(layout.is_open(Pane::Script(1)));
        assert!(!Layout::from_text(&layout.to_text()).is_open(Pane::Script(1)));
    }

    fn front_of(layout: &Layout, pane: Pane) -> bool {
        layout
            .dock
            .iter_leaves()
            .any(|(_, leaf)| leaf.tabs.get(leaf.active.0) == Some(&pane))
    }

    #[test]
    fn a_stylesheet_opened_in_the_background_stays_behind_the_ui_designer() {
        let mut layout = Layout::default();
        layout.open(Pane::UiDesigner);
        assert!(front_of(&layout, Pane::UiDesigner));
        // A UI Designer edit wrote to a stylesheet: its tab opens unfocused.
        layout.sync_scripts(&[3], None, None);
        assert!(layout.is_open(Pane::Script(3)), "the tab is there to click");
        assert!(
            front_of(&layout, Pane::UiDesigner),
            "the designer stays in front"
        );
        assert!(!front_of(&layout, Pane::Script(3)));
        // Opening it on purpose (the CSS button) brings it to the front.
        layout.sync_scripts(&[3], Some(3), Some(3));
        assert!(front_of(&layout, Pane::Script(3)));
        // Another background tab beside it doesn't take the front either.
        layout.sync_scripts(&[3, 4], None, Some(3));
        assert!(front_of(&layout, Pane::Script(3)));
        assert!(!front_of(&layout, Pane::Script(4)));
    }

    #[test]
    fn closing_the_scene_leaves_the_welcome_page_in_its_place() {
        let mut layout = Layout::default();
        let scene = layout.dock.find_tab(&Pane::Scene).unwrap();
        layout.close_scene();
        assert!(!layout.is_open(Pane::Scene));
        let welcome = layout.dock.find_tab(&Pane::Welcome).expect("welcome");
        assert_eq!(welcome, scene, "in the Scene's own place");
        assert!(front_of(&layout, Pane::Welcome));

        // Show Scene puts the Scene back there, and the page goes.
        layout.open(Pane::Scene);
        layout.keep_a_document();
        assert_eq!(
            layout.dock.find_tab(&Pane::Scene).map(|at| at.node),
            Some(scene.node)
        );
        assert!(!layout.is_open(Pane::Welcome));
    }

    #[test]
    fn the_welcome_page_shows_only_while_no_document_is_open() {
        let mut layout = Layout::default();
        layout.close_scene();
        // A script opens where the page was, and the page goes.
        layout.sync_scripts(&[7], Some(7), Some(7));
        layout.keep_a_document();
        assert!(layout.is_open(Pane::Script(7)));
        assert!(!layout.is_open(Pane::Welcome));
        // Closing the last document brings it back.
        layout.sync_scripts(&[], None, None);
        layout.keep_a_document();
        assert!(layout.is_open(Pane::Welcome));
        // With the Scene open it never shows.
        let mut layout = Layout::default();
        layout.keep_a_document();
        assert!(!layout.is_open(Pane::Welcome));
        // And it isn't toggled from the View menu.
        layout.toggle(Pane::Welcome);
        assert!(!layout.is_open(Pane::Welcome));
    }

    #[test]
    fn the_scene_comes_back_beside_open_scripts() {
        let mut layout = Layout::default();
        layout.sync_scripts(&[3], Some(3), Some(3));
        layout.close_scene();
        assert!(!layout.is_open(Pane::Welcome), "a script is open");
        layout.open(Pane::Scene);
        let scene = layout.dock.find_tab(&Pane::Scene).unwrap();
        let script = layout.dock.find_tab(&Pane::Script(3)).unwrap();
        assert_eq!(scene.node, script.node, "beside the script, not split off");
    }

    #[test]
    fn a_saved_layout_with_the_scene_closed_loads() {
        let mut layout = Layout::default();
        layout.close_scene();
        let loaded = Layout::from_text(&layout.to_text());
        assert!(loaded.is_open(Pane::Welcome));
        assert!(!loaded.is_open(Pane::Scene));
    }

    #[test]
    fn showing_scene_from_welcome_leaves_scene_active() {
        // Reproduces the bug where closing Scene (leaving Welcome as the only
        // tab in that leaf) and then calling Show Scene left `leaf.active`
        // pointing past the end of `leaf.tabs`, rendering a black screen.
        let mut layout = Layout::default();
        // The Scene starts as its leaf's only tab, so Welcome is the sole tab.
        layout.close_scene();
        assert!(layout.is_open(Pane::Welcome));
        assert!(!layout.is_open(Pane::Scene));

        layout.open(Pane::Scene);
        layout.keep_a_document();
        assert!(layout.is_open(Pane::Scene));
        assert!(!layout.is_open(Pane::Welcome));
        let found = layout.dock.find_tab(&Pane::Scene).unwrap();
        let node = &layout.dock[found.surface][found.node];
        let egui_dock::Node::Leaf(leaf) = node else {
            panic!("expected leaf node");
        };
        assert_eq!(
            leaf.tabs.get(leaf.active.0),
            Some(&Pane::Scene),
            "Scene must be the active tab immediately (active={:?}, tabs={:?})",
            leaf.active,
            leaf.tabs
        );
    }

    #[test]
    fn pane_groups_cover_every_closable_panel_once() {
        let mut seen = std::collections::HashSet::new();
        for group in Pane::GROUPS {
            assert!(
                !group.panes.is_empty(),
                "{} should not be empty",
                group.label
            );
            for &pane in group.panes {
                assert!(
                    seen.insert(pane),
                    "{pane:?} appeared in more than one PaneGroup"
                );
            }
        }
        for &pane in Pane::CLOSABLE {
            assert!(
                seen.contains(&pane),
                "{pane:?} is in Pane::CLOSABLE but missing from Pane::GROUPS"
            );
        }
        assert_eq!(seen.len(), Pane::CLOSABLE.len());
    }
}
