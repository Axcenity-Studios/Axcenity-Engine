//! The command registry (unified Phase 70). Every menu item and ribbon
//! button is a [`Command`] here, listed by [`EditorApp::palette_commands`]
//! and run by [`EditorApp::run_command`] the way its menu or button runs
//! it. Universal search lists them through `search.rs`; the window is
//! `command_palette.rs`.

use crate::command_palette::Entry;
use crate::ribbon_tabs::{ActiveTab, BuiltInTab};
use crate::shortcuts;
use crate::terrain_studio::TerrainTool;
use crate::theme::ThemeChoice;
use axcenity_locale::{tr, tr_args, tr_key};

use super::files::ExportTarget;
use super::quantities::QuantitiesFormat;
use super::settings;
use super::solid::SolidAction;
use super::*;

/// Where the recent commands are saved between runs.
pub(super) const RECENT_COMMANDS_KEY: &str = "recent commands";

/// One viewport overlay of View ▸ Overlays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Overlay {
    Colliders,
    Raycasts,
    Bounds,
    Emitters,
    NavMesh,
    AgentPaths,
    Constraints,
    Contacts,
    Bodies,
    Water,
    Streaming,
    LightProbes,
    Culling,
    Skeletons,
    Clearances,
}

impl Overlay {
    pub(super) const ALL: [Overlay; 15] = [
        Overlay::Colliders,
        Overlay::Raycasts,
        Overlay::Bounds,
        Overlay::Emitters,
        Overlay::NavMesh,
        Overlay::AgentPaths,
        Overlay::Constraints,
        Overlay::Contacts,
        Overlay::Bodies,
        Overlay::Water,
        Overlay::Streaming,
        Overlay::LightProbes,
        Overlay::Culling,
        Overlay::Skeletons,
        Overlay::Clearances,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Overlay::Colliders => "Colliders",
            Overlay::Raycasts => "Raycasts",
            Overlay::Bounds => "Bounds",
            Overlay::Emitters => "Emitters",
            Overlay::NavMesh => "Nav Mesh",
            Overlay::AgentPaths => "Agent Paths",
            Overlay::Constraints => "Constraints",
            Overlay::Contacts => "Contacts",
            Overlay::Bodies => "Bodies",
            Overlay::Water => "Water",
            Overlay::Streaming => "Streaming",
            Overlay::LightProbes => "Light Probes",
            Overlay::Culling => "Culling",
            Overlay::Skeletons => "Skeletons",
            Overlay::Clearances => "Code Checks",
        }
    }

    pub(super) fn flag(self, overlays: &mut viewport::OverlayToggles) -> &mut bool {
        match self {
            Overlay::Colliders => &mut overlays.colliders,
            Overlay::Raycasts => &mut overlays.raycasts,
            Overlay::Bounds => &mut overlays.bounds,
            Overlay::Emitters => &mut overlays.emitters,
            Overlay::NavMesh => &mut overlays.nav_mesh,
            Overlay::AgentPaths => &mut overlays.agent_paths,
            Overlay::Constraints => &mut overlays.constraints,
            Overlay::Contacts => &mut overlays.contacts,
            Overlay::Bodies => &mut overlays.bodies,
            Overlay::Water => &mut overlays.water,
            Overlay::Streaming => &mut overlays.streaming,
            Overlay::LightProbes => &mut overlays.light_probes,
            Overlay::Culling => &mut overlays.culling,
            Overlay::Skeletons => &mut overlays.skeletons,
            Overlay::Clearances => &mut overlays.clearances,
        }
    }
}

/// One of the Snapping group's switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SnapSwitch {
    Move,
    Rotate,
    Surfaces,
    Collisions,
    Join,
    Points,
    Edges,
}

impl SnapSwitch {
    const ALL: [SnapSwitch; 7] = [
        SnapSwitch::Move,
        SnapSwitch::Rotate,
        SnapSwitch::Surfaces,
        SnapSwitch::Collisions,
        SnapSwitch::Join,
        SnapSwitch::Points,
        SnapSwitch::Edges,
    ];

    fn label(self) -> &'static str {
        match self {
            SnapSwitch::Move => "Move",
            SnapSwitch::Rotate => "Rotate",
            SnapSwitch::Surfaces => "Surfaces",
            SnapSwitch::Collisions => "Collisions",
            SnapSwitch::Join => "Join Surfaces",
            SnapSwitch::Points => "Snap Points",
            SnapSwitch::Edges => "Edges",
        }
    }

    fn flag(self, snap: &mut Snap) -> &mut bool {
        match self {
            SnapSwitch::Move => &mut snap.move_on,
            SnapSwitch::Rotate => &mut snap.rotate_on,
            SnapSwitch::Surfaces => &mut snap.surfaces,
            SnapSwitch::Collisions => &mut snap.collisions,
            SnapSwitch::Join => &mut snap.join,
            SnapSwitch::Points => &mut snap.points,
            SnapSwitch::Edges => &mut snap.edges,
        }
    }
}

/// File ▸ Build Game's entry for a VR setting: "VR Headset: Optional".
pub(super) fn vr_label(vr: axcenity_project::VrSupport) -> String {
    format!("VR Headset: {}", vr.label())
}

/// File ▸ Build Game's loading screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LoadingChoice {
    Splash,
    Nothing,
    Gui(String),
}

/// Something a menu item or ribbon button does.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Command {
    NewProject,
    OpenProject,
    Save,
    VersionHistory,
    ShareTeamCreate,
    JoinTeamCreate,
    SetUpCollaborate,
    AxcenityAccount,
    SaveCheckpoint,
    BackUpProject,
    SaveAsTemplate,
    Input,
    CloseProject,
    Import,
    /// File > Import > Match Photo…: the Scene View's camera found from a
    /// site photo (`app/photo_match.rs`).
    MatchPhoto,
    /// File > Export as Model…: the selection (or the world) as a .glb or
    /// .obj for other programs (`app/export_model.rs`).
    ExportModel,
    /// File > Export Quantities as CSV… / JSON…: the Quantities panel's
    /// takeoff written to a file.
    ExportQuantities(QuantitiesFormat),
    /// File > Export > Print Floor Plan…: the building's levels laid out
    /// on paper, saved as PDF or SVG (`app/plan_print.rs`).
    PrintFloorPlan,
    /// File > Export > 360° Panorama…: the scene all round the editor's
    /// camera as one picture (`app/panorama.rs`).
    ExportPanorama,
    /// `None`: for this OS.
    BuildGame(Option<ExportTarget>),
    /// File ▸ Build Game's build profile, by name (R13).
    BuildProfile(String),
    LoadingScreen(LoadingChoice),
    WaitForScript,
    /// File ▸ Build Game's Game Console switch (Phase 71).
    DeveloperConsole,
    /// File ▸ Build Game's Ray Traced Look by Default switch (RL2).
    RayTracedByDefault,
    /// File ▸ Build Game's VR Headset choice (VR8).
    BuiltGameVr(axcenity_project::VrSupport),
    OpenStylesheet,
    NewStylesheet,
    CheckAssets,
    OrganizeTexturePacks,
    PutBackTextureMaps,
    SetUpAutocomplete,
    Settings,
    Quit,
    Undo,
    Redo,
    Rename,
    Duplicate,
    DropToSurface,
    Delete,
    Theme(ThemeChoice),
    Appearance,
    TogglePane(Pane),
    ShowScene,
    ResetLayout,
    /// View › Fold the Right Column: the Explorer and Properties column to
    /// a strip of tabs, or back (`layout/fold.rs`).
    FoldRightColumn,
    /// View ▸ Layout's presets (design system V17).
    LayoutPreset(crate::layout::Preset),
    /// A layout saved by name.
    SavedLayout(String),
    SaveLayout,
    LightCones,
    /// Viewport > Game UI: the game's Screens while editing (P3.2).
    GameUi,
    /// Stream While Editing (roadmap R16.3).
    StreamEditing,
    ViewCube,
    /// Viewport > Wind Dial.
    WindDial,
    /// Viewport > Viewport Bar.
    ViewportBar,
    /// Viewport > Ray Tracing Badge.
    RayBadge,
    Grid,
    MovementGuide,
    ViewportSettings,
    ViewMode(ViewMode),
    Overlay(Overlay),
    NewRibbonTab,
    RibbonTab(BuiltInTab),
    /// A mode on the rail (`ribbon_tabs/modes.rs`).
    Mode(crate::ribbon_tabs::modes::Mode),
    Learn,
    About,
    /// Help > Check for Updates…: Settings > Updates, checking.
    CheckForUpdates,
    /// Debug > Graphics Benchmark…
    GraphicsBenchmark,
    /// The Sequencer's Render Movie button: the Render Movie window.
    RenderMovie,
    /// Debug > Animator Inspector… (AP6)
    AnimatorInspector,
    PanicDuringPlay,
    /// The ribbon's Pause on errors switch (roadmap G6).
    PauseOnErrors,
    /// Play, or Continue at a breakpoint.
    Play,
    /// Run without a player (roadmap G14).
    Run,
    /// The Play menu: where Play shows the game, then Play.
    PlayIn(crate::play::window::PlayWindow),
    Stop,
    Tool(Tool),
    EditPivot,
    ResetPivot,
    /// The ribbon's Physics Drop: drop the selected parts under physics.
    PhysicsDrop,
    /// Build ▸ Anchor: anchor the selected parts, or let them go.
    Anchor,
    /// Effects ▸ Particles: a ParticleEmitter set up as this kind in each
    /// selected part.
    AddParticles(axcenity_core::ParticleType),
    /// Effects ▸ Particles ▸ Burst: 20 particles from the selected parts'
    /// emitters.
    ParticleBurst,
    /// World ▸ Lights ▸ Remove their lights: every light out of the
    /// selected parts.
    RemovePartLights,
    /// The ribbon's Paint Surfaces: the scene paint brush on or off.
    PaintSurfaces,
    Snap(SnapSwitch),
    CollisionGroups,
    Insert(Insertable),
    /// Quick Building's house (an index into `quick_houses::HOUSES`).
    QuickHouse(usize),
    BakeProbes,
    /// Fill with Probes (roadmap R18.4).
    FillProbes,
    Solid(SolidAction),
    Weld,
    /// New Sketch (the Build tab's Sketch group).
    NewSketch,
    /// The Pull tool, on or off (the Sketch group's Pull).
    Pull,
    /// Drawing on any surface with this tool, on or off (the Sketch
    /// group's Line, Rectangle, Circle and Arc).
    Draw(crate::viewport::sketch::SketchTool),
    /// The Offset tool, on or off (the Sketch group's Offset).
    Offset,
    /// The selection mirrored one way (the Sketch group's Flip).
    Flip(super::flip::FlipAxis),
    /// A guide tool, on or off (the Sketch group's Guides).
    Guide(crate::viewport::guide_tool::GuideToolKind),
    /// Every guide taken away (the Sketch group's Guides).
    DeleteGuides,
    /// A built-in environment preset applied (Properties with nothing
    /// selected, Environment presets), so "evening" in search finds one.
    EnvironmentPreset(&'static str),
    /// Nothing selected and Properties shown: the scene's time of day,
    /// weather and environment presets (search "time of day").
    SceneSettings,
    /// The Draw Road tool for a kind of road, on or off (the Terrain
    /// group's Road).
    Road(axcenity_procedural::PathPreset),
    /// The Measure tool, on or off (the Build tab's Measure group).
    Measure,
    /// The section view, on or off (the Measure group's Section).
    Section,
    /// Check Overlaps (the Measure group's Overlaps).
    CheckOverlaps,
    /// A review pin (the Measure group's Pin).
    AddPin,
    /// The Measure tool's path kept as Dimensions.
    KeepDimensions,
    /// The Phases window (the Measure group's Phases).
    Phases,
    /// The review kit's panel (the Measure group's Review Panel).
    InsertReviewKit,
    MakeDrivable,
    /// Transport ▸ Buses ▸ City Bus: a built-in vehicle, by name
    /// (`procedural::vehicles::KINDS`).
    VehicleKind(&'static str),
    /// Transport ▸ Trains ▸ Train line or Metro ▸ Metro line.
    TransitLine(axcenity_procedural::transit::Mode),
    /// Transport ▸ Metro ▸ Metro train.
    MetroTrain,
    /// Transport ▸ Ferries ▸ Ferry route.
    FerryRoute,
    /// Transport ▸ Roads ▸ Street pieces, Trains ▸ Level crossing or
    /// Buses ▸ Bus stop: the Place panel opened on that shelf.
    PlaceShelf(super::place_browser::Shelf),
    /// `None` stops the Constraint tool.
    Constraint(Option<ClassName>),
    InsertScript(ClassName),
    InsertControls,
    InsertGameMenu,
    TerrainStudio,
    ModelStudio,
    TreeStudio,
    /// Insert ▸ Nature ▸ Rocks and wood ▸ Debris Studio.
    DebrisStudio,
    /// Insert ▸ Nature's species: a tree grown from that species' recipe.
    InsertTree(axcenity_procedural::tree::Preset),
    /// Insert ▸ Nature ▸ a species ▸ Street size: that species grown smaller
    /// for streets, its crown lifted.
    InsertStreetTree(axcenity_procedural::tree::Preset),
    /// Insert ▸ Nature ▸ Rocks and wood: a piece of that kind for the
    /// environment picked there.
    InsertDebris(axcenity_procedural::debris::Kind),
    /// Insert ▸ Nature ▸ Ivy on the selection: that kind of ivy grown over
    /// the selected parts.
    GrowIvy(super::ivy::IvyStyle),
    GrowEdgeWeeds(axcenity_procedural::edge_weeds::Amount),
    /// Insert ▸ Nature ▸ Hedge from the selection: each selected block
    /// becomes a clipped hedge of that kind.
    MakeHedge(axcenity_procedural::hedge::HedgeLook),
    /// A "Rocks and Wood" scatter palette for that environment.
    DebrisPalette(axcenity_procedural::debris::Environment),
    /// Turn the scene's rocks and wood into that environment's.
    SwitchDebris(axcenity_procedural::debris::Environment),
    /// Terrain ▸ Street kit: that piece (`street_kit::KIT`'s name), a span
    /// along from the selected pole and strung to it, or in front of the
    /// camera.
    InsertStreetPiece(&'static str),
    /// Insert ▸ Decals: a wear decal (a crack, a worn line, a stain...).
    InsertWearDecal(axcenity_procedural::wear_decals::WearDecal),
    /// Insert ▸ Decals ▸ Road Wear scatter palette.
    RoadWearPalette,
    NewWearDecalLook,
    /// Character Studio on the selected character (the Animate tab's
    /// Studios group).
    CharacterStudio,
    /// The Scatter pane (the ribbon's Terrain group).
    Scatter,
    /// A Floor Plan drawing tool (the ribbon's Architecture group),
    /// inserting a plan first if none is being edited.
    PlanTool(crate::viewport::floor_plan::PlanTool),
    /// A roof over the floor plan being edited.
    AddPlanRoof,
    /// A ceiling or wall lamp in the floor plan the view is on (the
    /// Lights menu's lamp rows).
    PlaceLamp(super::building_lamps::Lamp),
    TerrainTool(TerrainTool),
    /// A button on a plugin's toolbar.
    PluginButton {
        plugin: usize,
        button: u32,
    },
    /// A command a plugin made (`plugin:CreateAction`, API 3).
    PluginAction {
        plugin: usize,
        action: u64,
    },
    /// Search (Ctrl+K). Ctrl+Shift+P and Ctrl+P open it too, straight
    /// from their keys (`app/search.rs`), so they aren't commands.
    Search,
    FindInScripts,
    /// Update Scripts: old names in scripts changed to the names now.
    UpdateScripts,
}

/// A command and its row in the palette.
pub(super) struct CommandEntry {
    pub command: Command,
    pub entry: Entry,
    /// The title and detail in English, which the synonym table matches
    /// whatever language the row is shown in.
    pub title_en: String,
    pub detail_en: String,
}

/// What a Quick Open row opens.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum OpenTarget {
    Script(String),
    Asset(String),
    /// `None`: the start level.
    Level(Option<String>),
    Instance(InstanceId),
}

/// The insertables the ribbon's buttons and dropdowns offer, by group.
fn ribbon_insertables() -> Vec<(&'static str, Vec<Insertable>)> {
    let all = |lists: &[&[Insertable]]| lists.concat();
    vec![
        ("Parts", Insertable::PARTS.to_vec()),
        (
            "Effects",
            all(&[
                &Insertable::AUDIO,
                &[Insertable::ParticleEmitter],
                &[Insertable::ProjectedDecal, Insertable::Decal],
                &Insertable::LENS,
                &Insertable::VOLUMES,
            ]),
        ),
        (
            "Lights & Sky",
            all(&[&Insertable::LIGHTS, &Insertable::PROBES, &Insertable::SKY]),
        ),
        (
            "Gameplay",
            all(&[
                &Insertable::HUMANOIDS,
                &Insertable::CHARACTERS,
                &Insertable::HEALTH,
                &Insertable::TOOLS,
                &Insertable::AGENTS,
                &Insertable::SPLINES,
                &Insertable::INTERACTION,
                &Insertable::SEATS,
                &[Insertable::Coin],
                &Insertable::MOVING,
                &Insertable::SPAWNING,
                &Insertable::CHECKPOINTS,
                &Insertable::CAMERAS,
                &Insertable::VEHICLES,
                &Insertable::NATURE,
            ]),
        ),
        ("Constraints", Insertable::CONSTRAINTS.to_vec()),
        (
            "UI",
            vec![
                Insertable::ScreenGui,
                Insertable::Frame,
                Insertable::ScrollingFrame,
                Insertable::Table,
                Insertable::PageLayout,
                Insertable::Page,
                Insertable::BillboardGui,
                Insertable::TextLabel,
                Insertable::TextButton,
                Insertable::ImageLabel,
                Insertable::TextBox,
                Insertable::Slider,
                Insertable::Toggle,
                Insertable::Dropdown,
                Insertable::ProgressBar,
                Insertable::HealthBar,
                Insertable::Counter,
                Insertable::TitleScreen,
                Insertable::GameResult,
            ],
        ),
    ]
}

impl EditorApp {
    /// Every command, as the palette lists it: File, Edit, View, Help (and
    /// Debug in debug builds), then the ribbon's groups, then plugins'
    /// toolbar buttons. Each row's aliases are what its menu item or button
    /// says, so searching that finds it.
    pub(super) fn palette_commands(&self, ctx: &egui::Context) -> Vec<CommandEntry> {
        let mut list = Vec::new();
        let project = self.project.is_some();
        let playing = self.playing();
        let editing = project && !playing;
        let not_editing = if playing {
            tr_key("Press Stop to edit.")
        } else {
            tr_key("Open a project first.")
        };
        let mut add = |command: Command,
                       title: &str,
                       detail: &str,
                       aliases: &[&str],
                       shortcut: Option<String>,
                       enabled: Result<(), &str>| {
            let key = match &command {
                Command::PluginButton { .. } | Command::PluginAction { .. } => {
                    format!("plugin {detail} {title}")
                }
                other => format!("{other:?}"),
            };
            // Keys from the shortcut table (design system V16).
            let shortcut = shortcut
                .or_else(|| shortcuts::for_command(&key).map(|action| action.menu_text(ctx)));
            // Shown in the editor's language; the English title stays
            // searchable as an alias.
            let shown = tr(title);
            let detail_en = detail.to_owned();
            let detail = detail.split(" › ").map(tr).collect::<Vec<_>>().join(" › ");
            let mut entry = Entry::new(key, shown, detail);
            entry.aliases = aliases.iter().map(|alias| (*alias).to_owned()).collect();
            if shown != title {
                entry.aliases.push(title.to_owned());
            }
            entry.shortcut = shortcut;
            if let Err(why) = enabled {
                entry.enabled = false;
                entry.disabled = tr(why).to_owned();
            }
            list.push(CommandEntry {
                command,
                entry,
                title_en: title.to_owned(),
                detail_en,
            });
        };
        let when = |on: bool, why: &'static str| if on { Ok(()) } else { Err(why) };

        // File.
        add(
            Command::NewProject,
            tr_key("New Project…"),
            tr_key("File"),
            &[],
            None,
            Ok(()),
        );
        add(
            Command::OpenProject,
            tr_key("Open Project…"),
            tr_key("File"),
            &[],
            None,
            Ok(()),
        );
        add(
            Command::Save,
            tr_key("Save"),
            tr_key("File"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::VersionHistory,
            tr_key("Version History…"),
            tr_key("File"),
            &[],
            None,
            when(editing, not_editing),
        );
        let solo = self.team.is_none();
        add(
            Command::ShareTeamCreate,
            tr_key("Start Collaborate Session…"),
            tr_key("File"),
            &["collaborate", "multiplayer editing", "invite", "host"],
            None,
            when(
                editing && solo,
                tr_key("Open a project, stop Play, and leave any session first."),
            ),
        );
        add(
            Command::JoinTeamCreate,
            tr_key("Join Collaborate Session…"),
            tr_key("File"),
            &["collaborate", "invite link", "join session"],
            None,
            when(
                editing && solo,
                tr_key("Open a project, stop Play, and leave any session first."),
            ),
        );
        add(
            Command::SetUpCollaborate,
            tr_key("Set Up Collaborate…"),
            tr_key("File"),
            &["collaborate", "tailscale", "setup", "network"],
            None,
            Ok(()),
        );
        add(
            Command::AxcenityAccount,
            tr_key("Axcenity Account…"),
            tr_key("File"),
            &[
                "account",
                "sign in",
                "cloud",
                "sync",
                "axcenity.com",
                "upload",
            ],
            None,
            Ok(()),
        );
        add(
            Command::SaveCheckpoint,
            tr_key("Save Checkpoint…"),
            tr_key("File"),
            &["version", "pin", "history"],
            None,
            when(editing, not_editing),
        );
        add(
            Command::BackUpProject,
            tr_key("Back Up Project"),
            tr_key("File"),
            &["zip", "backup", "archive"],
            None,
            when(editing, not_editing),
        );
        add(
            Command::SaveAsTemplate,
            tr_key("Save as Template…"),
            tr_key("File"),
            &["template", "starter", "axtemplate", "new project"],
            None,
            when(editing, not_editing),
        );
        add(
            Command::Input,
            tr_key("Input…"),
            tr_key("File"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::CloseProject,
            tr_key("Close Project"),
            tr_key("File"),
            &[],
            None,
            when(editing, not_editing),
        );
        add(
            Command::Import,
            tr_key("Import…"),
            tr_key("File"),
            &[],
            None,
            when(editing, not_editing),
        );
        add(
            Command::MatchPhoto,
            tr_key("Match Photo…"),
            tr_key("File"),
            &[
                "photo",
                "camera match",
                "vanishing point",
                "site photo",
                "background image",
                "perspective",
            ],
            None,
            when(editing, not_editing),
        );
        add(
            Command::ExportModel,
            tr_key("Export as Model…"),
            tr_key("File"),
            &[
                "glb",
                "gltf",
                "obj",
                "blender",
                "sketchup",
                "export building",
            ],
            None,
            when(editing, not_editing),
        );
        add(
            Command::ExportQuantities(QuantitiesFormat::Csv),
            tr_key("Export Quantities as CSV…"),
            tr_key("File"),
            &["takeoff", "bill of materials", "spreadsheet"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::ExportQuantities(QuantitiesFormat::Json),
            tr_key("Export Quantities as JSON…"),
            tr_key("File"),
            &["takeoff", "bill of materials"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::PrintFloorPlan,
            tr_key("Print Floor Plan…"),
            tr_key("File"),
            &[
                "pdf",
                "svg",
                "sheet",
                "drawing",
                "plot",
                "export plan",
                "blueprint",
            ],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::ExportPanorama,
            tr_key("Export 360° Panorama…"),
            tr_key("File"),
            &[
                "360",
                "panorama",
                "equirectangular",
                "photo sphere",
                "vr",
                "render",
            ],
            None,
            when(editing, not_editing),
        );
        add(
            Command::BuildGame(None),
            tr_key("Build Game for This OS"),
            "File › Build Game",
            &["For this OS"],
            None,
            when(editing, not_editing),
        );
        for (target, label) in [
            (ExportTarget::Windows, "For Windows"),
            (ExportTarget::MacOS, "For macOS"),
            (ExportTarget::Linux, "For Linux"),
        ] {
            add(
                Command::BuildGame(Some(target)),
                &format!("Build Game {}", label.replacen("For", "for", 1)),
                "File › Build Game",
                &[label],
                None,
                when(editing, not_editing),
            );
        }
        if let Some(open) = &self.project {
            let profiles = axcenity_project::BuildProfiles::read(&open.folder).unwrap_or_default();
            for name in profiles.names() {
                add(
                    Command::BuildProfile(name.clone()),
                    &tr_args("Build Profile: {name}", &[("name", &name)]),
                    "File › Build Game",
                    &[&name],
                    None,
                    Ok(()),
                );
            }
            let mut choices = vec![
                (LoadingChoice::Splash, "Axcenity splash".to_owned()),
                (LoadingChoice::Nothing, "None".to_owned()),
            ];
            let workspace = self.world.workspace();
            for id in self.world.descendants(workspace) {
                if let Some(gui) = self.world.get(id)
                    && gui.class() == ClassName::ScreenGui
                    && !choices
                        .iter()
                        .any(|(choice, _)| *choice == LoadingChoice::Gui(gui.name().to_owned()))
                {
                    choices.push((
                        LoadingChoice::Gui(gui.name().to_owned()),
                        gui.name().to_owned(),
                    ));
                }
            }
            let saved = &open.loading_screen.screen_gui;
            if !saved.is_empty() && !choices.iter().any(|(_, name)| name == saved) {
                choices.push((
                    LoadingChoice::Gui(saved.clone()),
                    format!("{saved} (missing)"),
                ));
            }
            for (choice, label) in choices {
                add(
                    Command::LoadingScreen(choice),
                    &tr_args("Loading Screen: {label}", &[("label", &label)]),
                    "File › Build Game",
                    &[&label],
                    None,
                    Ok(()),
                );
            }
            add(
                Command::WaitForScript,
                tr_key("Loading Screen: Wait for a Script"),
                "File › Build Game",
                &["Wait for a script"],
                None,
                Ok(()),
            );
            add(
                Command::DeveloperConsole,
                tr_key("Game Console in Built Games"),
                "File › Build Game",
                &["Game Console (F9)"],
                None,
                Ok(()),
            );
            add(
                Command::RayTracedByDefault,
                tr_key("Ray Traced Look by Default in Built Games"),
                "File › Build Game",
                &["Ray Traced Look by Default"],
                None,
                Ok(()),
            );
            for vr in axcenity_project::VrSupport::ALL {
                let label = vr_label(vr);
                add(
                    Command::BuiltGameVr(vr),
                    &tr_args("{label} in Built Games", &[("label", &label)]),
                    "File › Build Game",
                    &[&label],
                    None,
                    Ok(()),
                );
            }
        }
        add(
            Command::OpenStylesheet,
            tr_key("Open Stylesheet…"),
            tr_key("File"),
            &[],
            None,
            when(editing, not_editing),
        );
        add(
            Command::NewStylesheet,
            tr_key("New Stylesheet"),
            tr_key("File"),
            &[],
            None,
            when(editing, not_editing),
        );
        add(
            Command::CheckAssets,
            tr_key("Check Assets"),
            tr_key("File"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::OrganizeTexturePacks,
            tr_key("Move Texture Maps into Folders…"),
            tr_key("Assets"),
            &[
                "Organize Texture Packs",
                "Group texture maps into folders",
                "Tidy textures",
            ],
            None,
            when(editing, not_editing),
        );
        add(
            Command::PutBackTextureMaps,
            tr_key("Put Back Moved Texture Maps…"),
            tr_key("Assets"),
            &[
                "Missing textures after Organize",
                "Undo Organize Texture Packs",
            ],
            None,
            when(editing, not_editing),
        );
        add(
            Command::SetUpAutocomplete,
            tr_key("Set Up VS Code Autocomplete"),
            tr_key("File"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::Settings,
            tr_key("Settings…"),
            tr_key("File"),
            &["Settings"],
            None,
            Ok(()),
        );
        add(
            Command::Quit,
            tr_key("Quit"),
            tr_key("File"),
            &[],
            None,
            Ok(()),
        );

        // Edit.
        let busy = self.viewport.is_dragging() || playing;
        // A step of the tab in use (`undo_target.rs`).
        let steps = self.undo_steps();
        let undo = steps.undo.first().map(|label| format!("Undo {label}"));
        let redo = steps.redo.first().map(|label| format!("Redo {label}"));
        add(
            Command::Undo,
            undo.as_deref().unwrap_or(tr_key("Undo")),
            tr_key("Edit"),
            &["Undo"],
            None,
            when(
                undo.is_some() && !self.undo_busy(),
                tr_key("Nothing to undo."),
            ),
        );
        add(
            Command::Redo,
            redo.as_deref().unwrap_or(tr_key("Redo")),
            tr_key("Edit"),
            &["Redo"],
            None,
            when(
                redo.is_some() && !self.undo_busy(),
                tr_key("Nothing to redo."),
            ),
        );
        let selected = self.selected;
        let renamable = selected
            .and_then(|id| self.world.get(id))
            .is_some_and(properties::can_rename)
            && !playing;
        let editable =
            selected.is_some_and(|id| tree::check_editable(&self.world, id).is_ok()) && !busy;
        let deletable =
            selected.is_some_and(|id| tree::check_delete(&self.world, id).is_ok()) && !busy;
        add(
            Command::Rename,
            tr_key("Rename"),
            tr_key("Edit"),
            &[],
            None,
            when(renamable, tr_key("Select something to rename.")),
        );
        add(
            Command::Duplicate,
            tr_key("Duplicate"),
            tr_key("Edit"),
            &[],
            None,
            when(editable, tr_key("Select something to duplicate.")),
        );
        add(
            Command::DropToSurface,
            tr_key("Drop to Surface"),
            tr_key("Edit"),
            &["Snap to floor", "Drop to ground", "End"],
            None,
            when(editable, tr_key("Select something to drop.")),
        );
        add(
            Command::Delete,
            tr_key("Delete"),
            tr_key("Edit"),
            &[],
            None,
            when(deletable, tr_key("Select something to delete.")),
        );
        add(
            Command::Search,
            tr_key("Search…"),
            tr_key("Edit"),
            // Its old names, and the two other ways in (Ctrl+Shift+P,
            // Ctrl+P), so someone who knows them from elsewhere finds it.
            &[
                "Search everything",
                "Command palette",
                "Quick Open",
                "Find",
                "Go to",
                "Go to file",
            ],
            None,
            Ok(()),
        );
        add(
            Command::FindInScripts,
            tr_key("Find in Scripts…"),
            tr_key("Edit"),
            &["Search", "Replace"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::UpdateScripts,
            tr_key("Update Scripts…"),
            tr_key("Edit"),
            &["Rename", "Old names", "Upgrade"],
            None,
            when(
                project && !self.playing(),
                tr_key("Open a project, and press Stop first."),
            ),
        );

        // View.
        for choice in ThemeChoice::ALL {
            let label = match choice {
                ThemeChoice::System => "Match System",
                other => other.label(),
            };
            add(
                Command::Theme(choice),
                &tr_args("Theme: {label}", &[("label", &label)]),
                tr_key("Settings"),
                &[label],
                None,
                Ok(()),
            );
        }
        add(
            Command::Appearance,
            tr_key("Appearance…"),
            tr_key("Settings"),
            &[],
            None,
            Ok(()),
        );
        for &pane in Pane::CLOSABLE {
            let shown = if self.layout.is_open(pane) {
                "Hide"
            } else {
                "Show"
            };
            add(
                Command::TogglePane(pane),
                &format!("{shown} {} Panel", pane.label()),
                "View › Panels",
                // The ribbon's button for the Material panel says what it is.
                &if pane == Pane::Material {
                    vec![pane.label(), tr("Material Editor")]
                } else {
                    vec![pane.label()]
                },
                None,
                Ok(()),
            );
        }
        add(
            Command::ShowScene,
            tr_key("Show Scene"),
            "View › Panels",
            &["Scene View"],
            None,
            Ok(()),
        );
        add(
            Command::ResetLayout,
            tr_key("Reset Layout"),
            "View › Panels",
            &[],
            None,
            Ok(()),
        );
        add(
            Command::FoldRightColumn,
            if self.layout.is_folded() {
                tr_key("Unfold the Right Column")
            } else {
                tr_key("Fold the Right Column")
            },
            "View › Panels",
            &[
                "Collapse",
                "Hide Properties",
                "Hide Explorer",
                "Sidebar",
                "More room",
            ],
            None,
            Ok(()),
        );
        for preset in crate::layout::Preset::ALL {
            add(
                Command::LayoutPreset(preset),
                &tr_args("Layout: {layout}", &[("layout", &tr(preset.label()))]),
                "View › Layout",
                &[preset.label(), "Workspace"],
                None,
                Ok(()),
            );
        }
        for (name, _) in &self.saved_layouts.0 {
            add(
                Command::SavedLayout(name.clone()),
                &tr_args("Layout: {name}", &[("name", &name)]),
                "View › Layout",
                &[name.as_str()],
                None,
                Ok(()),
            );
        }
        add(
            Command::SaveLayout,
            tr_key("Save Current Layout…"),
            "View › Layout",
            &["Workspace"],
            None,
            Ok(()),
        );
        // The Viewport menu is about the open scene: off with no project.
        add(
            Command::LightCones,
            tr_key("Light Cones"),
            tr_key("Viewport"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::GameUi,
            tr_key("Game UI"),
            tr_key("Viewport"),
            &["HUD", "Screens", "Show UI", "Hide UI", "Development GUI"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::StreamEditing,
            tr_key("Stream While Editing"),
            tr_key("Viewport"),
            &["Streaming", "Large worlds", "Editor performance"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::ViewCube,
            tr_key("View Cube"),
            tr_key("Viewport"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::WindDial,
            tr_key("Wind Dial"),
            tr_key("Viewport"),
            &[
                "Wind",
                "GlobalWind",
                "Wind direction",
                "Wind strength",
                "Wind sock",
            ],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::ViewportBar,
            tr_key("Viewport Bar"),
            tr_key("Viewport"),
            &["Camera speed", "FPS", "Draw calls", "Wireframe", "Shaded"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::RayBadge,
            tr_key("Ray Tracing Badge"),
            tr_key("Viewport"),
            &["RTX", "Hide ray tracing badge"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::Grid,
            tr_key("Grid"),
            tr_key("Viewport"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::MovementGuide,
            tr_key("Movement Guide"),
            tr_key("Viewport"),
            &["Move overlay", "Distance", "Snap guide"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::ViewportSettings,
            tr_key("Viewport Settings…"),
            tr_key("Viewport"),
            &[],
            None,
            when(project, tr_key("Open a project first.")),
        );
        for mode in ViewMode::all() {
            add(
                Command::ViewMode(mode),
                &tr_args("View Mode: {mode}", &[("mode", &tr(mode.label()))]),
                "Viewport › View Mode",
                &[mode.label()],
                None,
                when(project, tr_key("Open a project first.")),
            );
        }
        for overlay in Overlay::ALL {
            add(
                Command::Overlay(overlay),
                &tr_args("Overlay: {overlay}", &[("overlay", &tr(overlay.label()))]),
                "Viewport › Overlays",
                &[overlay.label()],
                None,
                when(project, tr_key("Open a project first.")),
            );
        }
        // The + after the ribbon's tabs is named by its tooltip.
        add(
            Command::NewRibbonTab,
            tr_key("New Ribbon Tab…"),
            tr_key("View"),
            &["Make your own tab from any of the ribbon's groups."],
            None,
            Ok(()),
        );
        // The rail's modes, and each tab they show by its old name and its
        // name in its mode's row of pages.
        for mode in crate::ribbon_tabs::modes::Mode::ALL {
            add(
                Command::Mode(mode),
                &tr_args("Mode: {mode}", &[("mode", &mode.label())]),
                tr_key("View"),
                &[mode.label()],
                None,
                Ok(()),
            );
        }
        for tab in BuiltInTab::ALL {
            add(
                Command::RibbonTab(tab),
                &tr_args("Ribbon Tab: {tab}", &[("tab", &tr(tab.label()))]),
                tr_key("View"),
                &[tab.label(), crate::ribbon_tabs::modes::page_label(tab)],
                None,
                Ok(()),
            );
        }

        // Help, and Debug in debug builds.
        add(
            Command::Learn,
            tr_key("Learn"),
            tr_key("Help"),
            &[],
            None,
            when(
                project,
                tr_key("Learn is on the start screen until a project is open."),
            ),
        );
        add(
            Command::CheckForUpdates,
            tr_key("Check for Updates…"),
            tr_key("Help"),
            &["Update", "New version"],
            None,
            Ok(()),
        );
        add(
            Command::About,
            tr_key("About Axcenity"),
            tr_key("Help"),
            &[],
            None,
            Ok(()),
        );
        add(
            Command::GraphicsBenchmark,
            tr_key("Graphics Benchmark…"),
            tr_key("Debug"),
            &["Benchmark", "Graphics settings", "Performance", "GPU"],
            None,
            Ok(()),
        );
        add(
            Command::RenderMovie,
            tr_key("Render Movie…"),
            tr_key("Sequencer"),
            &["Movie", "Video", "Film", "MP4", "Export video", "Cutscene"],
            None,
            when(
                self.sequencer.doc.is_some(),
                tr_key("Open a sequence in the Sequencer tab first."),
            ),
        );
        add(
            Command::AnimatorInspector,
            tr_key("Animator Inspector…"),
            tr_key("Debug"),
            &["Animation", "State machine", "Debug animation", "Bones"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        if cfg!(debug_assertions) {
            add(
                Command::PanicDuringPlay,
                tr_key("Panic during Play"),
                tr_key("Debug"),
                &[],
                None,
                when(playing, tr_key("Press Play first.")),
            );
        }

        // The ribbon.
        let ribbon = |group: &str| format!("Ribbon › {group}");
        let (play, play_alias) = if self.paused() {
            (tr_key("Continue"), "Continue")
        } else {
            (tr_key("Play"), "Play")
        };
        add(
            Command::Play,
            play,
            &ribbon(tr_key("Game")),
            &[play_alias],
            None,
            when(
                (!playing || self.paused()) && project,
                tr_key("Open a project, and press Stop."),
            ),
        );
        add(
            Command::Run,
            tr_key("Run"),
            &ribbon(tr_key("Game")),
            &["Run without a player", "Simulate"],
            None,
            when(
                !playing && project,
                tr_key("Open a project, and press Stop."),
            ),
        );
        for mode in crate::play::window::PlayWindow::ALL {
            let title = match mode {
                crate::play::window::PlayWindow::Viewport => "Play in the Scene View",
                crate::play::window::PlayWindow::Windowed => "Play in a Window",
                crate::play::window::PlayWindow::Fullscreen => "Play Fullscreen",
                crate::play::window::PlayWindow::WindowedFullscreen => {
                    "Play in Windowed Fullscreen"
                }
                crate::play::window::PlayWindow::Headset => "Play in the VR Headset",
            };
            add(
                Command::PlayIn(mode),
                title,
                &ribbon(tr_key("Game")),
                &[
                    mode.label(),
                    mode.short_label(),
                    "Play in",
                    "Separate window",
                ],
                None,
                if mode.offered() {
                    when(
                        project && !(playing && self.running()),
                        tr_key("Open a project, and stop Run."),
                    )
                } else {
                    when(
                        false,
                        tr_key("VR headsets are played on Windows and Linux for now."),
                    )
                },
            );
        }
        add(
            Command::Stop,
            tr_key("Stop"),
            &ribbon(tr_key("Game")),
            &[],
            None,
            when(playing, tr_key("The game isn't playing.")),
        );
        add(
            Command::PauseOnErrors,
            tr_key("Pause on errors"),
            &ribbon(tr_key("Clients")),
            &["Break on errors", "Debugger"],
            None,
            Ok(()),
        );
        for tool in Tool::ALL {
            let group = if Tool::TRANSFORM.contains(&tool) {
                "Tools"
            } else {
                "Build"
            };
            let key = tool.key().map(|key| key.name().to_owned());
            add(
                Command::Tool(tool),
                &tr_args("{tool} Tool", &[("tool", &tr(tool.label()))]),
                &ribbon(group),
                &[tool.label()],
                key,
                Ok(()),
            );
        }
        add(
            Command::PhysicsDrop,
            tr_key("Physics Drop"),
            &ribbon(tr_key("Build")),
            &["Simulate Physics", "Drop", "Scatter with Physics", "Settle"],
            None,
            when(
                self.can_physics_drop(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("Select parts or a Model first.")
                },
            ),
        );
        let parts = self.tool_parts();
        add(
            Command::Anchor,
            tr_key("Anchor"),
            &ribbon(tr_key("Build")),
            &["Anchored", "Unanchor", "Pin", "Freeze", "Lock in place"],
            Some(shortcuts::Action::Anchor.menu_text(ctx)),
            when(
                !playing && !parts.is_empty(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("Select the parts to anchor.")
                },
            ),
        );
        for kind in axcenity_core::ParticleType::ALL {
            add(
                Command::AddParticles(kind),
                &tr_args("{kind} Particles", &[("kind", &kind.as_str())]),
                &ribbon(tr_key("Effects")),
                &["ParticleEmitter", "Emitter", "Emission", "Effect"],
                None,
                when(
                    !playing && !parts.is_empty(),
                    if playing {
                        tr_key("Press Stop to edit.")
                    } else {
                        tr_key("Select the parts to give it to.")
                    },
                ),
            );
        }
        for lamp in super::building_lamps::Lamp::ALL {
            add(
                Command::PlaceLamp(lamp),
                lamp.label(),
                &ribbon(tr_key("Lights")),
                lamp.words(),
                None,
                if playing {
                    Err(tr_key("Press Stop to edit."))
                } else if self.plan_for_lamp().is_none() {
                    Err(super::building_lamps::NO_PLAN)
                } else {
                    Ok(())
                },
            );
        }
        add(
            Command::RemovePartLights,
            tr_key("Remove lights from the selected parts"),
            &ribbon(tr_key("Lights")),
            &["Remove their lights", "Delete lights", "Lights off"],
            None,
            when(
                !playing && !parts.is_empty(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("Select parts first.")
                },
            ),
        );
        add(
            Command::ParticleBurst,
            tr_key("Burst from the selected parts"),
            &ribbon(tr_key("Effects")),
            &["Emit", "Particles", "Test particles"],
            None,
            when(
                !playing
                    && !build_tools::lights_in(&self.world, &parts, ClassName::ParticleEmitter)
                        .is_empty(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("The selected parts have no ParticleEmitter.")
                },
            ),
        );
        add(
            Command::PaintSurfaces,
            tr_key("Paint Surfaces"),
            &ribbon(tr_key("Build")),
            &[
                "Surface Paint",
                "Vertex Paint",
                "Texture Paint",
                "Blend Materials",
                "Paint Layers",
            ],
            None,
            when(
                !playing && !self.surface_brush_parts().is_empty(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("Select a part to paint first.")
                },
            ),
        );
        add(
            Command::EditPivot,
            tr_key("Edit Pivot"),
            &ribbon(tr_key("Tools")),
            &["Pivot", "Pivot Point", "Pivot Tool"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::ResetPivot,
            tr_key("Reset Pivot"),
            &ribbon(tr_key("Tools")),
            &["Center Pivot"],
            None,
            when(
                !playing
                    && crate::viewport::pivot_target(&self.world, &self.selection, self.selected)
                        .is_some(),
                if playing {
                    tr_key("Press Stop to edit.")
                } else {
                    tr_key("Select a Part or Model first.")
                },
            ),
        );
        for switch in SnapSwitch::ALL {
            add(
                Command::Snap(switch),
                &tr_args("Snap: {switch}", &[("switch", &tr(switch.label()))]),
                &ribbon(tr_key("Snapping")),
                &[switch.label()],
                None,
                Ok(()),
            );
        }
        add(
            Command::CollisionGroups,
            tr_key("Collision Groups…"),
            &ribbon(tr_key("Snapping")),
            &[],
            None,
            Ok(()),
        );
        for (group, insertables) in ribbon_insertables() {
            for what in insertables {
                let mut aliases = vec![what.label()];
                match what {
                    Insertable::ParticleEmitter => aliases.push("Particles"),
                    Insertable::ScreenGui => aliases.push("Screen"),
                    Insertable::TitleScreen => {
                        aliases.extend(["Title", "Start screen", "Main menu", "Start button"]);
                    }
                    Insertable::GameResult => {
                        aliases.extend(["Win", "Lose", "Game over", "You win", "Play again"]);
                    }
                    // Its button in Transport ▸ Planes.
                    Insertable::Airliner => aliases.push("Parked airliner"),
                    // Its button beside Floor Plan, and its class.
                    Insertable::BuildingGenerator => {
                        aliases.extend(["Quick Building", "Building Generator"]);
                    }
                    _ => {}
                }
                add(
                    Command::Insert(what),
                    &tr_args("Insert {what}", &[("what", &tr(what.label()))]),
                    &ribbon(group),
                    &aliases,
                    None,
                    when(!playing, tr_key("Press Stop to edit.")),
                );
            }
        }
        add(
            Command::BakeProbes,
            tr_key("Bake Probes"),
            &ribbon(tr_key("Lights & Sky")),
            &[],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::FillProbes,
            tr_key("Fill with Probes"),
            &ribbon(tr_key("Lights & Sky")),
            &["light probe volume", "global illumination"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        let parts = self.solid_parts();
        for action in SolidAction::ALL {
            let group = if SolidAction::FIT.contains(&action) {
                tr_key("Terrain")
            } else {
                tr_key("Combine")
            };
            add(
                Command::Solid(action),
                action.label(),
                &ribbon(group),
                &[],
                None,
                when(
                    !playing && action.usable(&self.world, &parts),
                    if playing {
                        tr_key("Press Stop to edit.")
                    } else {
                        action.needs()
                    },
                ),
            );
        }
        add(
            Command::NewSketch,
            tr_key("New Sketch"),
            &ribbon(tr_key("Sketch")),
            &["extrude", "bezier", "profile", "hole", "cad"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::Pull,
            tr_key("Pull"),
            &ribbon(tr_key("Sketch")),
            &["push", "extrude", "face", "thicken", "grow", "resize"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        {
            use crate::viewport::sketch::SketchTool;
            for (tool, label, words) in [
                (
                    SketchTool::Line,
                    tr_key("Line"),
                    &["draw", "path", "polyline", "shape", "face"][..],
                ),
                (
                    SketchTool::Rectangle,
                    tr_key("Rectangle"),
                    &["draw", "square", "box", "shape", "face"][..],
                ),
                (
                    SketchTool::Circle,
                    tr_key("Circle"),
                    &["draw", "round", "disc", "shape", "face"][..],
                ),
                (
                    SketchTool::Arc,
                    tr_key("Arc"),
                    &["draw", "arch", "curve", "shape", "face"][..],
                ),
            ] {
                add(
                    Command::Draw(tool),
                    label,
                    &ribbon(tr_key("Sketch")),
                    words,
                    None,
                    when(!playing, tr_key("Press Stop to edit.")),
                );
            }
        }
        {
            use crate::viewport::guide_tool::GuideToolKind;
            for (kind, label, words) in [
                (
                    GuideToolKind::Line,
                    tr_key("Guide"),
                    &[
                        "guide line",
                        "tape measure",
                        "construction line",
                        "guide point",
                    ][..],
                ),
                (
                    GuideToolKind::Angle,
                    tr_key("Angle Guide"),
                    &["protractor", "angle", "guide line", "construction line"][..],
                ),
            ] {
                add(
                    Command::Guide(kind),
                    label,
                    &ribbon(tr_key("Sketch")),
                    words,
                    None,
                    when(!playing, tr_key("Press Stop to edit.")),
                );
            }
            add(
                Command::DeleteGuides,
                tr_key("Delete All Guides"),
                &ribbon(tr_key("Sketch")),
                &["clear guides", "remove guides", "erase guides"],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        let has_selection = !self.selection_roots().is_empty();
        for axis in super::flip::FlipAxis::ALL {
            add(
                Command::Flip(axis),
                tr_key(axis.label()),
                &ribbon(tr_key("Sketch")),
                &["mirror", "flip along", "reflect", "turn over"],
                None,
                when(
                    !playing && has_selection,
                    if playing {
                        tr_key("Press Stop to edit.")
                    } else {
                        tr_key("Select the parts or models to flip first.")
                    },
                ),
            );
        }
        add(
            Command::Offset,
            tr_key("Offset"),
            &ribbon(tr_key("Sketch")),
            &["inset", "outline", "border", "frame", "copy edge"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::Measure,
            tr_key("Measure"),
            &ribbon(tr_key("Measure")),
            &[
                "distance",
                "length",
                "area",
                "volume",
                "ruler",
                "tape",
                "dimension",
                "slope",
            ],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::AddPin,
            tr_key("Pin"),
            &ribbon(tr_key("Measure")),
            &["annotation", "note", "comment", "review", "markup", "issue"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        let measured = self
            .measure_tool
            .as_ref()
            .is_some_and(|tool| tool.points.len() > 1);
        add(
            Command::KeepDimensions,
            tr_key("Keep as Dimensions"),
            &ribbon(tr_key("Measure")),
            &["dimension", "annotate", "label", "length", "callout"],
            None,
            when(!playing, tr_key("Press Stop to edit.")).and_then(|()| {
                when(
                    measured,
                    tr_key("Turn on Measure and click two or more points first."),
                )
            }),
        );
        add(
            Command::Phases,
            tr_key("Phases"),
            &ribbon(tr_key("Measure")),
            &[
                "renovation",
                "existing",
                "demolish",
                "demolition",
                "new construction",
                "phase",
            ],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::InsertReviewKit,
            tr_key("Review Panel"),
            &ribbon(tr_key("Measure")),
            &[
                "review",
                "walkthrough",
                "presentation",
                "client",
                "options",
                "variants",
            ],
            None,
            when(!playing, tr_key("Press Stop to edit.")).and_then(|()| {
                when(
                    self.project.is_some(),
                    tr_key("Save the world as a project first: the review panel is files in it."),
                )
            }),
        );
        add(
            Command::Section,
            tr_key("Section"),
            &ribbon(tr_key("Measure")),
            &[
                "cut",
                "cutaway",
                "plan view",
                "clip",
                "slice",
                "inside",
                "x-ray",
                "section box",
            ],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::CheckOverlaps,
            tr_key("Overlaps"),
            &ribbon(tr_key("Measure")),
            &[
                "interference",
                "clash",
                "collision",
                "intersect",
                "check",
                "overlapping parts",
            ],
            None,
            Ok(()),
        );
        let can_weld = !crate::constraints::weld_pairs(&self.world, &self.tool_parts()).is_empty();
        add(
            Command::Weld,
            tr_key("Weld"),
            &ribbon(tr_key("Constraints")),
            &[],
            None,
            when(
                !playing && can_weld,
                tr_key("Select two or more parts to weld."),
            ),
        );
        let can_drive = self
            .selected
            .is_some_and(|id| crate::explorer::can_make_drivable(&self.world, id));
        add(
            Command::MakeDrivable,
            tr_key("Make Selected Model Drivable"),
            &ribbon(tr_key("Vehicles")),
            &[
                "Make Drivable",
                "vehicle",
                "car",
                "truck",
                "drivable",
                "wheels",
            ],
            None,
            when(
                !playing && can_drive,
                tr_key("Select a car or truck Model (without a VehicleSeat) to make it drivable."),
            ),
        );
        for kind in axcenity_procedural::vehicles::KINDS {
            add(
                Command::VehicleKind(kind.name),
                kind.name,
                &ribbon(tr_key("Buses")),
                &["bus", "vehicle", "drive"],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for (mode, label, group) in [
            (
                axcenity_procedural::transit::Mode::Train,
                tr_key("Train line"),
                tr_key("Trains"),
            ),
            (
                axcenity_procedural::transit::Mode::Metro,
                tr_key("Metro line"),
                tr_key("Metro"),
            ),
            (
                axcenity_procedural::transit::Mode::Bus,
                tr_key("Bus line"),
                tr_key("Buses"),
            ),
        ] {
            add(
                Command::TransitLine(mode),
                label,
                &ribbon(group),
                &["transit", "line", "route", "stops", "timetable"],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        add(
            Command::MetroTrain,
            tr_key("Metro train"),
            &ribbon(tr_key("Metro")),
            &["subway", "underground", "train", "metro cars"],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        add(
            Command::FerryRoute,
            tr_key("Ferry route"),
            &ribbon(tr_key("Ferries")),
            &[
                "ferry",
                "boat",
                "route",
                "slip",
                "sail",
                "destination",
                "transit",
            ],
            None,
            when(!playing, tr_key("Press Stop to edit.")),
        );
        {
            use super::place_browser::{Category, Shelf};
            for (shelf, label, group, words) in [
                (
                    Shelf::Category(Category::Roads),
                    tr_key("Street pieces"),
                    tr_key("Roads"),
                    &["street kit", "streetlights", "poles", "hydrants", "parking"][..],
                ),
                (
                    Shelf::Category(Category::Trains),
                    tr_key("Level crossing"),
                    tr_key("Trains"),
                    &["railroad crossing", "crossbuck", "gates"][..],
                ),
                (
                    Shelf::Category(Category::Buses),
                    tr_key("Bus stop"),
                    tr_key("Buses"),
                    &["shelter", "stop sign", "transit stop"][..],
                ),
            ] {
                add(
                    Command::PlaceShelf(shelf),
                    label,
                    &ribbon(group),
                    words,
                    None,
                    when(!playing, tr_key("Press Stop to edit.")),
                );
            }
        }
        // The scene's time and weather, and its environment presets
        // (fresh-eyes check 2026-12-29: "evening", "sunset" and "time of
        // day" found nothing).
        add(
            Command::SceneSettings,
            tr_key("Time of Day and Weather"),
            tr_key("Properties"),
            &[
                "time of day",
                "clock",
                "sun",
                "sunrise",
                "sunset",
                "day and night",
                "latitude",
                "weather",
                "scene settings",
            ],
            None,
            when(project, tr_key("Open a project first.")),
        );
        for name in axcenity_anim::environment::BUILT_IN {
            let label = axcenity_editor_kit::label_text::humanize(name, "");
            let words: &[&str] = match name {
                "Evening" => &["sunset", "dusk", "golden hour", "evening light"],
                "Overcast" => &["cloudy", "grey sky"],
                "Storm" => &["thunderstorm", "rain"],
                "SnowDay" => &["winter", "snow"],
                "SnowNight" => &["winter night", "night", "snow"],
                _ => &["sunny", "day", "noon"],
            };
            let mut aliases = vec!["environment preset", "light preset"];
            aliases.extend_from_slice(words);
            add(
                Command::EnvironmentPreset(name),
                &label,
                tr_key("Properties › Environment presets"),
                &aliases,
                None,
                if playing {
                    Err(tr_key("Press Stop to edit."))
                } else {
                    when(project, tr_key("Open a project first."))
                },
            );
        }
        for &class in crate::constraints::JOINTS
            .iter()
            .chain(crate::constraints::MOVERS.iter())
        {
            add(
                Command::Constraint(Some(class)),
                &tr_args("Constraint Tool: {class}", &[("class", &class)]),
                &ribbon(tr_key("Constraints")),
                &[class.as_str()],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        add(
            Command::Constraint(None),
            tr_key("Stop the Constraint Tool"),
            &ribbon(tr_key("Constraints")),
            &["Stop"],
            None,
            when(
                self.constraint_tool.is_some(),
                tr_key("The Constraint tool isn't on."),
            ),
        );
        add(
            Command::Import,
            tr_key("Import…"),
            &ribbon(tr_key("Models")),
            &[],
            None,
            when(editing, not_editing),
        );
        add(
            Command::ModelStudio,
            tr_key("Model Studio"),
            &ribbon(tr_key("Models")),
            &["Model Studio"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::TreeStudio,
            tr_key("Tree Studio"),
            &ribbon(tr_key("Nature")),
            &[
                "Tree Studio",
                "Tree Studio…",
                "tree generator",
                "foliage",
                "species",
            ],
            None,
            when(project, tr_key("Open a project first.")),
        );
        add(
            Command::DebrisStudio,
            tr_key("Debris Studio"),
            &ribbon(tr_key("Nature")),
            &[
                "Debris Studio",
                "Debris Studio…",
                "rock generator",
                "stone",
                "stick",
                "log",
                "rocks and wood",
            ],
            None,
            when(project, tr_key("Open a project first.")),
        );
        for species in axcenity_procedural::tree::Preset::ALL {
            // A species with a street size has its two sizes as Insert ▸
            // Nature ▸ <species> ▸ Full size and Street size: each is that
            // item's command too.
            let sized = axcenity_procedural::tree::TreeRecipe::street_size(species).is_some();
            let full: &[&str] = if sized {
                &[species.name(), "tree", "Full size"]
            } else {
                &[species.name(), "tree"]
            };
            add(
                Command::InsertTree(species),
                &tr_args("Insert {what}", &[("what", &tr(species.name()))]),
                &ribbon(tr_key("Nature")),
                full,
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
            if sized {
                add(
                    Command::InsertStreetTree(species),
                    &tr_args(
                        "Insert {what}, street size",
                        &[("what", &tr(species.name()))],
                    ),
                    &ribbon(tr_key("Nature")),
                    &[species.name(), "tree", "street", "small", "Street size"],
                    None,
                    when(!playing, tr_key("Press Stop to edit.")),
                );
            }
        }
        for kind in axcenity_procedural::debris::Kind::ALL {
            add(
                Command::InsertDebris(kind),
                &tr_args("Insert {what}", &[("what", &tr(kind.name()))]),
                &ribbon(tr_key("Nature")),
                &[kind.name(), "Rocks and wood", "debris", "rock", "wood"],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for style in super::ivy::IvyStyle::ALL {
            add(
                Command::GrowIvy(style),
                &tr_args(
                    "Grow ivy on the selection: {what}",
                    &[("what", &tr(style.name()))],
                ),
                &ribbon(tr_key("Nature")),
                &[
                    style.name(),
                    "ivy",
                    "vines",
                    "creeper",
                    "climbing plant",
                    "overgrown",
                ],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for look in axcenity_procedural::hedge::HedgeLook::ALL {
            let name = super::hedge::look_name(look);
            add(
                Command::MakeHedge(look),
                &tr_args("Draw a hedge: {what}", &[("what", &tr(name))]),
                &ribbon(tr_key("Nature")),
                &[
                    name,
                    "hedge",
                    "clipped hedge",
                    "topiary",
                    "privet",
                    "box",
                    "yew",
                ],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for amount in axcenity_procedural::edge_weeds::Amount::ALL {
            let name = super::edge_weeds::amount_name(amount);
            add(
                Command::GrowEdgeWeeds(amount),
                &tr_args(
                    "Edge weeds on the selection: {what}",
                    &[("what", &tr(name))],
                ),
                &ribbon(tr_key("Nature")),
                &[
                    name,
                    "weeds",
                    "dandelion",
                    "plantain",
                    "clover",
                    "grass",
                    "wall foot",
                    "kerb",
                ],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for piece in axcenity_procedural::street_kit::KIT {
            let label = super::street_kit::label(piece.name);
            add(
                Command::InsertStreetPiece(piece.name),
                &tr_args("Insert {what}", &[("what", &tr(label))]),
                &ribbon(tr_key("Roads")),
                &[
                    label,
                    piece.name,
                    "street kit",
                    "utility pole",
                    "power line",
                ],
                None,
                when(!playing, tr_key("Press Stop to edit.")),
            );
        }
        for decal in axcenity_procedural::wear_decals::WearDecal::ALL {
            add(
                Command::InsertWearDecal(decal),
                &tr_args("Insert {what}", &[("what", &tr(decal.label()))]),
                &ribbon(tr_key("Decals")),
                &[decal.label(), "decal", "wear", "road", "damage", "dirt"],
                None,
                when(project && !playing, tr_key("Open a project first.")),
            );
        }
        add(
            Command::RoadWearPalette,
            tr("Road Wear scatter palette"),
            &ribbon(tr_key("Decals")),
            &["road wear palette", "decals", "cracks", "scatter"],
            None,
            when(project && !playing, tr_key("Open a project first.")),
        );
        add(
            Command::NewWearDecalLook,
            tr("New look for the selected wear decals"),
            &ribbon(tr_key("Decals")),
            &[
                "new look",
                "decal",
                "wear",
                "random",
                "reroll",
                "seed",
                "variation",
            ],
            None,
            when(project && !playing, tr_key("Open a project first.")),
        );
        for environment in axcenity_procedural::debris::Environment::ALL {
            add(
                Command::DebrisPalette(environment),
                &tr_args(
                    "Scatter palette for {where}",
                    &[("where", &tr(environment.name()))],
                ),
                &ribbon(tr_key("Nature")),
                &[
                    environment.name(),
                    "rocks and wood palette",
                    "debris",
                    "scatter",
                ],
                None,
                when(project && !playing, tr_key("Open a project first.")),
            );
            add(
                Command::SwitchDebris(environment),
                &tr_args(
                    "Switch all to {where}",
                    &[("where", &tr(environment.name()))],
                ),
                &ribbon(tr_key("Nature")),
                &[
                    environment.name(),
                    "switch rocks and wood",
                    "environment",
                    "debris",
                ],
                None,
                when(project && !playing, tr_key("Open a project first.")),
            );
        }
        let character = self.selected.filter(|&id| {
            crate::character_workspace::game::editable_character(&self.world, id).is_some()
        });
        add(
            Command::CharacterStudio,
            tr_key("Character Studio"),
            &ribbon(tr_key("Studios")),
            &[
                "Character Studio",
                "Edit character",
                "Character creator",
                "Body",
                "Clothes",
            ],
            None,
            if playing {
                Err(tr_key("Press Stop to edit."))
            } else {
                when(
                    character.is_some(),
                    tr_key("Select a character in the Explorer or the viewport first."),
                )
            },
        );
        add(
            Command::Scatter,
            tr_key("Scatter"),
            &ribbon(tr_key("Terrain")),
            &["Scatter", "Foliage", "Paint foliage", "Scatter tool"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        {
            use axcenity_procedural::PathPreset;
            for (preset, label, words) in [
                (
                    PathPreset::Road,
                    tr_key("Road"),
                    &["Draw road", "Road tool", "country road", "lane"][..],
                ),
                (
                    PathPreset::Street,
                    tr_key("Street"),
                    &["Draw street", "curb", "kerb", "sidewalk", "pavement"][..],
                ),
                (
                    PathPreset::Highway,
                    tr_key("Highway"),
                    &["Draw highway", "divided road", "motorway", "freeway"][..],
                ),
                (
                    PathPreset::CobblestoneStreet,
                    tr_key("Cobblestone Street"),
                    &["Draw cobblestone street", "cobbles", "setts", "old town"][..],
                ),
                (
                    PathPreset::Alley,
                    tr_key("Alley"),
                    &["Draw alley", "back lane", "service lane"][..],
                ),
                (
                    PathPreset::GravelRoad,
                    tr_key("Gravel Road"),
                    &["Draw gravel road", "alley", "back road", "unpaved road"][..],
                ),
                (
                    PathPreset::DirtRoad,
                    tr_key("Dirt Road"),
                    &["Draw dirt road", "farm track", "lane", "unpaved road"][..],
                ),
                (
                    PathPreset::ConcretePath,
                    tr_key("Concrete Path"),
                    &["Draw path", "walkway", "concrete"][..],
                ),
                (
                    PathPreset::Boardwalk,
                    tr_key("Boardwalk"),
                    &["Draw boardwalk", "wooden path", "planks", "pier deck"][..],
                ),
                (
                    PathPreset::Footpath,
                    tr_key("Footpath"),
                    &["Draw footpath", "gravel path"][..],
                ),
                (
                    PathPreset::Trail,
                    tr_key("Trail"),
                    &["Draw trail", "dirt path", "hiking trail"][..],
                ),
                (
                    PathPreset::Railway,
                    tr_key("Railway"),
                    &[
                        "Draw railway",
                        "railroad",
                        "train track",
                        "rails",
                        "main line",
                    ][..],
                ),
                (
                    PathPreset::BranchLine,
                    tr_key("Branch Line"),
                    &["Draw branch line", "railroad", "train track", "wooden ties"][..],
                ),
                (
                    PathPreset::Siding,
                    tr_key("Siding"),
                    &["Draw siding", "railroad", "rusty track", "yard track"][..],
                ),
                (
                    PathPreset::DoubleTrack,
                    tr_key("Double Track"),
                    &[
                        "Draw double track",
                        "railroad",
                        "two tracks",
                        "train line",
                        "Metro track",
                    ][..],
                ),
            ] {
                add(
                    Command::Road(preset),
                    label,
                    &ribbon(if preset.rail() {
                        tr_key("Trains")
                    } else {
                        tr_key("Roads")
                    }),
                    words,
                    None,
                    if playing {
                        Err(tr_key("Press Stop to edit."))
                    } else {
                        when(project, tr_key("Open a project first."))
                    },
                );
            }
        }
        for tool in [
            crate::viewport::floor_plan::PlanTool::Wall,
            crate::viewport::floor_plan::PlanTool::Room,
            crate::viewport::floor_plan::PlanTool::Door,
            crate::viewport::floor_plan::PlanTool::Window,
            crate::viewport::floor_plan::PlanTool::Fixture,
            crate::viewport::floor_plan::PlanTool::CeilingLight,
            crate::viewport::floor_plan::PlanTool::Bay,
            crate::viewport::floor_plan::PlanTool::Balcony,
            crate::viewport::floor_plan::PlanTool::Stairs,
            crate::viewport::floor_plan::PlanTool::Ramp,
            crate::viewport::floor_plan::PlanTool::Railing,
            crate::viewport::floor_plan::PlanTool::Fence,
            crate::viewport::floor_plan::PlanTool::Column,
            crate::viewport::floor_plan::PlanTool::Beam,
            crate::viewport::floor_plan::PlanTool::Porch,
            crate::viewport::floor_plan::PlanTool::Skylight,
            crate::viewport::floor_plan::PlanTool::Chimney,
            crate::viewport::floor_plan::PlanTool::Gutter,
            crate::viewport::floor_plan::PlanTool::Downspout,
            crate::viewport::floor_plan::PlanTool::Roof,
        ] {
            let label = tool.label();
            // Its step's name too ("Doors & Windows"), so a search finds
            // the tool by what it's for; not "Roof", which is the Roof
            // command's own name (Skylight came first for "roof").
            let step = super::floor_plan_panel::Step::of_tool(tool)
                .filter(|&step| step != super::floor_plan_panel::Step::Roof)
                .map_or("", |step| step.label());
            add(
                Command::PlanTool(tool),
                label,
                &ribbon("Architecture"),
                &[label, step, "Floor plan", "Architecture", "Building"],
                None,
                when(editing, tr_key("Open a project, and press Stop to edit.")),
            );
        }
        for (index, house) in super::quick_houses::HOUSES.iter().enumerate() {
            add(
                Command::QuickHouse(index),
                house.name,
                &ribbon("Architecture"),
                &[
                    house.name,
                    "Quick Building",
                    "House",
                    "Architecture",
                    "Building",
                ],
                None,
                when(editing, tr_key("Open a project, and press Stop to edit.")),
            );
        }
        add(
            Command::AddPlanRoof,
            "Roof",
            &ribbon("Architecture"),
            &["Add Roof", "Floor plan roof", "Architecture", "Building"],
            None,
            when(editing, tr_key("Open a project, and press Stop to edit.")),
        );
        add(
            Command::InsertControls,
            tr_key("Insert Controls Menu"),
            &ribbon(tr_key("UI")),
            &["Controls"],
            None,
            when(editing, tr_key("Open a project, and press Stop to edit.")),
        );
        add(
            Command::InsertGameMenu,
            tr_key("Insert Game Menu"),
            &ribbon(tr_key("UI")),
            &["Game Menu", "pause", "settings", "escape"],
            None,
            when(editing, tr_key("Open a project, and press Stop to edit.")),
        );
        for class in explorer::SCRIPT_CLASSES {
            add(
                Command::InsertScript(class),
                &tr_args("Insert {what}", &[("what", &class)]),
                &ribbon(tr_key("Scripts")),
                &[class.as_str()],
                None,
                when(editing, not_editing),
            );
        }
        add(
            Command::TerrainStudio,
            tr_key("Terrain Studio"),
            &ribbon(tr_key("Terrain")),
            &["Terrain"],
            None,
            when(project, tr_key("Open a project first.")),
        );
        for tool in [
            TerrainTool::Raise,
            TerrainTool::Paint,
            TerrainTool::Grass,
            TerrainTool::Water,
            TerrainTool::Generate,
        ] {
            add(
                Command::TerrainTool(tool),
                &tr_args("Terrain Brush: {brush}", &[("brush", &tr(tool.label()))]),
                &ribbon(tr_key("Terrain")),
                &[tool.label()],
                None,
                when(editing, not_editing),
            );
        }

        // Plugins' toolbar buttons.
        for (index, plugin) in self.plugins.entries.iter().enumerate() {
            let Some(running) = &plugin.running else {
                continue;
            };
            for toolbar in running.toolbars() {
                for button in &toolbar.buttons {
                    add(
                        Command::PluginButton {
                            plugin: index,
                            button: button.id,
                        },
                        &button.name,
                        &format!("Plugin › {}", toolbar.name),
                        &[],
                        None,
                        when(
                            button.enabled && !playing,
                            tr_key("Plugins only run while editing."),
                        ),
                    );
                }
            }
        }
        // Plugins' commands (API 3), with their shortcuts.
        for (index, action) in self.plugins.actions() {
            let name = self.plugins.entries[index].found.name();
            let shortcut = action.shortcut.as_ref().map(|shortcut| {
                let text = shortcut.text();
                let taken = super::plugins::keyboard_shortcut(shortcut)
                    .is_some_and(|keys| super::plugins::editor_uses(&keys));
                if taken {
                    format!("{text} (the editor's)")
                } else {
                    text
                }
            });
            add(
                Command::PluginAction {
                    plugin: index,
                    action: action.id,
                },
                &action.text,
                &format!("Plugin › {name}"),
                &[action.key.as_str()],
                shortcut,
                when(!playing, tr_key("Plugins only run while editing.")),
            );
        }
        list
    }

    /// Does what `command`'s menu item or button does.
    pub(super) fn run_command(&mut self, ctx: &egui::Context, command: Command) {
        let playing = self.playing();
        match command {
            Command::NewProject => self.request_and_go_ahead(ctx, Discard::NewProject),
            Command::OpenProject => self.request_and_go_ahead(ctx, Discard::OpenAnother),
            Command::Save => {
                if self.project.is_some() {
                    self.save();
                }
            }
            Command::VersionHistory => self.version_history.open = true,
            Command::ShareTeamCreate => self.share_with_team_create(),
            Command::JoinTeamCreate => self.join_team_create(),
            Command::SetUpCollaborate => self.set_up_collaborate(),
            Command::AxcenityAccount => self.open_cloud_account(),
            Command::SaveCheckpoint => self.version_history.open_for_checkpoint(),
            Command::BackUpProject => self.back_up_project(false),
            Command::SaveAsTemplate => self.open_save_template(),
            Command::Input => self.input_settings.open = true,
            Command::CloseProject => self.request_and_go_ahead(ctx, Discard::CloseProject),
            Command::Import => self.import_with_dialog(axcenity_assets::PROJECT_TEXTURES_FOLDER),
            Command::MatchPhoto => self.open_photo_match(ctx),
            Command::ExportModel => self.export_model_with_dialog(),
            Command::ExportQuantities(format) => self.export_quantities(format),
            Command::PrintFloorPlan => self.open_print_window(ctx),
            Command::ExportPanorama => self.export_panorama_with_dialog(),
            Command::BuildGame(None) => self.export_game_with_dialog(),
            Command::BuildGame(Some(target)) => self.export_game_for_with_dialog(target),
            Command::BuildProfile(name) => self.pick_build_profile(&name),
            Command::LoadingScreen(choice) => {
                let Some(project) = &self.project else {
                    return;
                };
                let mut loading = project.loading_screen.clone();
                match choice {
                    LoadingChoice::Splash | LoadingChoice::Nothing => {
                        loading.screen_gui.clear();
                        self.set_loading_screen(loading);
                        self.set_show_splash(choice == LoadingChoice::Splash);
                    }
                    LoadingChoice::Gui(name) => {
                        loading.screen_gui = name;
                        self.set_loading_screen(loading);
                    }
                }
            }
            Command::DeveloperConsole => {
                if let Some(project) = &self.project {
                    let on = !project.developer_console;
                    self.set_developer_console(on);
                }
            }
            Command::RayTracedByDefault => {
                if let Some(project) = &self.project {
                    let on = !project.ray_traced_by_default;
                    self.set_ray_traced_by_default(on);
                }
            }
            Command::BuiltGameVr(vr) => self.set_vr_support(vr),
            Command::WaitForScript => {
                if let Some(project) = &self.project {
                    let mut loading = project.loading_screen.clone();
                    loading.wait_for_script = !loading.wait_for_script;
                    self.set_loading_screen(loading);
                }
            }
            Command::OpenStylesheet => self.open_stylesheet_with_dialog(),
            Command::NewStylesheet => self.new_stylesheet(),
            Command::CheckAssets => self.run_asset_check(),
            Command::OrganizeTexturePacks => self.organize_texture_packs(),
            Command::PutBackTextureMaps => self.put_back_texture_maps(),
            Command::SetUpAutocomplete => self.set_up_autocomplete(),
            Command::Settings => self.settings.open = true,
            Command::Quit => self.request_and_go_ahead(ctx, Discard::Quit),
            Command::Undo => self.undo(),
            Command::Redo => self.redo(),
            Command::Rename => {
                if let Some(id) = self.selected
                    && !playing
                {
                    self.explorer.start_rename(&self.world, id);
                }
            }
            Command::Duplicate => {
                if self.selected.is_some() {
                    self.duplicate_selected();
                }
            }
            Command::DropToSurface => self.drop_selection_to_surface(),
            Command::Delete => {
                if self.selected.is_some() {
                    self.delete_selected();
                } else {
                    self.delete_plants();
                }
            }
            Command::Theme(theme) => {
                let appearance = theme::Appearance {
                    theme,
                    ..self.appearance.clone()
                };
                self.set_appearance(ctx, appearance);
            }
            Command::Appearance => {
                self.settings.open = true;
                self.settings.page = settings::SettingsPage::Appearance;
            }
            Command::TogglePane(pane) if pane.is_tool_menu() => self.layout.toggle_menu(pane),
            Command::TogglePane(pane) => self.layout.toggle(pane),
            Command::ShowScene => self.layout.open(Pane::Scene),
            Command::ResetLayout => self.layout.reset(),
            Command::FoldRightColumn => self.layout.toggle_fold(),
            Command::LayoutPreset(preset) => self.layout.use_preset(preset),
            Command::SavedLayout(name) => self.use_saved_layout(&name),
            Command::SaveLayout => self.layout_name = Some(Default::default()),
            Command::LightCones => self.light_cones = !self.light_cones,
            Command::GameUi => self.game_ui = !self.game_ui,
            Command::StreamEditing => {
                self.overlays.stream_editing = !self.overlays.stream_editing;
            }
            Command::ViewCube => self.view_cube = !self.view_cube,
            Command::WindDial => self.wind_dial = !self.wind_dial,
            Command::ViewportBar => self.viewport_bar = !self.viewport_bar,
            Command::RayBadge => self.ray_badge = !self.ray_badge,
            Command::Grid => self.grid = !self.grid,
            Command::MovementGuide => self.move_guide = !self.move_guide,
            Command::ViewportSettings => {
                self.settings.open = true;
                self.settings.page = settings::SettingsPage::Viewport;
            }
            Command::ViewMode(mode) => self.view_mode = mode,
            Command::Overlay(overlay) => {
                let flag = overlay.flag(&mut self.overlays);
                *flag = !*flag;
            }
            Command::NewRibbonTab => self.ribbon_tabs.edit(None),
            Command::RibbonTab(tab) => self.ribbon_tabs.set_active(ActiveTab::BuiltIn(tab)),
            Command::Mode(mode) => self.ribbon_tabs.set_mode(mode),
            Command::Learn => {
                if self.project.is_some() {
                    self.learn_open = !self.learn_open;
                }
            }
            Command::About => self.about_open = true,
            Command::CheckForUpdates => self.open_updates(),
            Command::GraphicsBenchmark => self.open_graphics_benchmark(),
            Command::RenderMovie => self.open_render_movie(),
            Command::AnimatorInspector => self.open_animator_inspector(),
            Command::PanicDuringPlay => {
                if let Some(session) = &mut self.play {
                    session.panic_next_frame();
                }
            }
            Command::PauseOnErrors => {
                self.set_pause_on_error(!self.play_settings.pause_on_error);
            }
            Command::Play => {
                if self.paused() {
                    self.continue_play();
                } else if playing {
                    self.pause_play();
                } else if self.project.is_some() {
                    self.play();
                }
            }
            Command::Run => {
                if !playing && self.project.is_some() {
                    self.run();
                }
            }
            Command::PlayIn(mode) => {
                if self.project.is_some() {
                    self.play_in(mode);
                }
            }
            Command::Stop => self.stop(),
            Command::Tool(tool) => self.toggle_tool(tool),
            Command::PhysicsDrop if !playing => self.start_physics_drop(),
            Command::PhysicsDrop => {}
            Command::Anchor => self.toggle_anchored(),
            Command::AddParticles(kind) => {
                self.apply_tool_action(build_tools::ToolAction::AddEmitter(kind))
            }
            Command::ParticleBurst => self.apply_tool_action(build_tools::ToolAction::Burst),
            Command::RemovePartLights => {
                self.lighting_menu_action(super::lights::LightMenu::RemoveFromParts)
            }
            Command::PaintSurfaces => self.toggle_surface_brush(),
            Command::EditPivot if !playing => self.edit_pivot = !self.edit_pivot,
            Command::ResetPivot if !playing => self.reset_pivot(),
            Command::EditPivot | Command::ResetPivot => {}
            Command::Snap(switch) => {
                let flag = switch.flag(&mut self.snap);
                *flag = !*flag;
            }
            Command::CollisionGroups => self.collision_groups.open = true,
            Command::Insert(what) if !playing => {
                let near = self.selected;
                self.act(Action::Insert { what, near });
            }
            Command::InsertTree(species) if !playing => {
                let near = self.selected;
                self.insert_tree_species(species, near);
            }
            Command::InsertStreetTree(species) if !playing => {
                let near = self.selected;
                self.insert_street_tree(species, near);
            }
            Command::InsertDebris(kind) if !playing => {
                let near = self.selected;
                self.insert_debris(kind, near);
            }
            Command::GrowIvy(style) if !playing => self.grow_ivy(style),
            Command::GrowEdgeWeeds(amount) if !playing => self.grow_edge_weeds(amount),
            Command::MakeHedge(look) if !playing => self.start_hedge(look),
            Command::InsertStreetPiece(piece) if !playing => {
                let near = self.selected;
                self.insert_street_piece(piece, near);
            }
            Command::DebrisPalette(environment) if !playing => {
                self.new_debris_palette(environment);
            }
            Command::SwitchDebris(environment) if !playing => {
                self.switch_debris_environment(environment);
            }
            Command::InsertWearDecal(decal) if !playing => {
                let near = self.selected;
                self.insert_wear_decal(decal, near);
            }
            Command::RoadWearPalette if !playing => self.new_road_wear_palette(),
            Command::NewWearDecalLook if !playing => self.new_wear_decal_look(),
            Command::BakeProbes if !playing => self.bake_probes_asked = true,
            Command::FillProbes if !playing => {
                self.fill_with_probes();
            }
            Command::Solid(action) if !playing => self.solid_action(action),
            Command::Weld if !playing => self.weld_selected(),
            Command::NewSketch if !playing => self.start_sketch(),
            Command::Pull if !playing => self.toggle_pull_tool(),
            Command::Draw(tool) if !playing => self.toggle_draw_tool(tool),
            Command::Offset if !playing => self.toggle_offset_tool(),
            Command::Flip(axis) if !playing => self.flip_selected(axis),
            Command::Guide(kind) if !playing => self.toggle_guide_tool(kind),
            Command::DeleteGuides if !playing => self.delete_all_guides(),
            Command::Road(preset) if !playing => self.toggle_road_tool(preset),
            Command::Measure if !playing => self.toggle_measure_tool(),
            Command::Section if !playing => self.toggle_section(),
            Command::CheckOverlaps => self.check_overlaps(ctx),
            Command::AddPin if !playing => {
                self.add_pin();
            }
            Command::KeepDimensions if !playing => {
                self.keep_dimensions();
            }
            Command::Phases if !playing => self.toggle_phases(ctx),
            Command::InsertReviewKit if !playing => self.insert_review_kit(),
            Command::MakeDrivable if !playing => {
                if let Some(id) = self.selected {
                    self.make_drivable(id);
                }
            }
            Command::VehicleKind(name) if !playing => self.insert_vehicle_kind(name, self.selected),
            Command::TransitLine(mode) if !playing => self.insert_transit_line(mode),
            Command::MetroTrain if !playing => self.insert_metro_train(),
            Command::FerryRoute if !playing => self.insert_ferry_route(),
            Command::PlaceShelf(shelf) if !playing => self.open_place(Some(shelf)),
            Command::EnvironmentPreset(name) if !playing => self.apply_environment_preset(name),
            Command::SceneSettings => {
                self.select_from_viewport(None);
                self.layout.open(Pane::Properties);
            }
            Command::Constraint(class) => {
                if !playing || class.is_none() {
                    self.pick_constraint_tool(class);
                }
            }
            Command::InsertScript(class) if !playing => self.act(Action::InsertScript(class)),
            Command::InsertControls if !playing => self.insert_controls_ui(),
            Command::InsertGameMenu if !playing => self.insert_game_menu(),
            Command::TerrainStudio => self.show_terrain_studio(),
            Command::ModelStudio => self.layout.open(Pane::ModelStudio),
            Command::TreeStudio => self.open_tree_studio(),
            Command::DebrisStudio => self.open_debris_studio(),
            Command::CharacterStudio => {
                if let Some(id) = self.selected {
                    // A failure is said in the Output.
                    let _ = self.edit_in_character_studio(id);
                }
            }
            Command::Scatter => self.open_scatter(),
            Command::PlanTool(tool) if !playing => self.pick_plan_tool(tool),
            Command::AddPlanRoof if !playing => self.search_roof(ctx),
            Command::QuickHouse(index) if !playing => self.insert_quick_house(index),
            Command::PlaceLamp(lamp) if !playing => self.place_lamp(lamp),
            Command::TerrainTool(tool) if !playing => self.pick_terrain_tool(tool),
            Command::PluginButton { plugin, button } if !playing => {
                self.click_plugin_button(plugin, button);
            }
            Command::PluginAction { plugin, action } if !playing => {
                self.trigger_plugin_action(plugin, action);
            }
            Command::Search => self.palette.toggle(),
            Command::FindInScripts => self.find.show_and_focus(),
            Command::UpdateScripts => self.ask_update_scripts(),
            Command::Insert(_)
            | Command::InsertTree(_)
            | Command::InsertStreetTree(_)
            | Command::InsertDebris(_)
            | Command::GrowIvy(_)
            | Command::GrowEdgeWeeds(_)
            | Command::MakeHedge(_)
            | Command::InsertStreetPiece(_)
            | Command::DebrisPalette(_)
            | Command::SwitchDebris(_)
            | Command::InsertWearDecal(_)
            | Command::RoadWearPalette
            | Command::NewWearDecalLook
            | Command::BakeProbes
            | Command::FillProbes
            | Command::Solid(_)
            | Command::Weld
            | Command::NewSketch
            | Command::Pull
            | Command::Draw(_)
            | Command::Offset
            | Command::Flip(_)
            | Command::Guide(_)
            | Command::DeleteGuides
            | Command::Road(_)
            | Command::Measure
            | Command::Section
            | Command::AddPin
            | Command::KeepDimensions
            | Command::Phases
            | Command::InsertReviewKit
            | Command::MakeDrivable
            | Command::VehicleKind(_)
            | Command::TransitLine(_)
            | Command::MetroTrain
            | Command::FerryRoute
            | Command::PlaceShelf(_)
            | Command::EnvironmentPreset(_)
            | Command::InsertScript(_)
            | Command::InsertControls
            | Command::InsertGameMenu
            | Command::TerrainTool(_)
            | Command::PlanTool(_)
            | Command::AddPlanRoof
            | Command::QuickHouse(_)
            | Command::PlaceLamp(_)
            | Command::PluginButton { .. }
            | Command::PluginAction { .. } => {
                self.output.error("Press Stop to edit.");
            }
        }
    }

    /// Opens or selects what a Quick Open row names: a script in its tab, a
    /// material or data table in its tab and other assets in the Assets
    /// panel, a level (asking to save first), or an Instance selected.
    pub(super) fn open_target(&mut self, ctx: &egui::Context, target: OpenTarget) {
        match target {
            OpenTarget::Script(path) => self.open_script(&path, None),
            OpenTarget::Asset(path) => {
                if axcenity_assets::is_material_file(&path) {
                    self.open_material(&path);
                } else if axcenity_assets::is_data_table(&path) {
                    self.open_data_table(&path);
                } else {
                    self.layout.open(Pane::Assets);
                    self.asset_browser.reveal(&path);
                }
            }
            OpenTarget::Level(level) => {
                let open = self.project.as_ref().and_then(|p| p.level.clone());
                if open != level {
                    self.request_and_go_ahead(ctx, Discard::OpenLevel(level));
                }
            }
            OpenTarget::Instance(id) => {
                self.select_from_viewport(Some(id));
                self.layout.open(Pane::Explorer);
            }
        }
    }
}
