//! Universal search's index (Ctrl+K; `command_palette.rs` draws it).
//!
//! The index is a list of [`SearchProvider`]s, each filling one bucket of
//! rows. A provider says, with [`SearchProvider::stamp`], a number that
//! stays the same while what it lists does: the index asks it for rows again
//! only when that number changes, so creating, renaming, deleting or moving
//! an object, a script or an asset shows at once, and nothing is listed
//! again on a keystroke. Rows point at what they open with a
//! [`SearchTarget`]: commands through [`Command`] (the one command
//! registry, shared with the menus, the ribbon and the shortcut table),
//! objects by their [`InstanceId`], files by path.
//!
//! A new editor system makes itself searchable by adding a provider to
//! [`SearchIndex::new`] (or with [`SearchIndex::register`]); nothing else
//! here changes. Menu items and ribbon buttons are found already, as
//! [`Command`]s.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::command_palette::{Category, Entry, Hit};
use crate::find_in_scripts::FindAction;
use crate::ribbon_tabs::BuiltInTab;

use super::command_palette::{Command, OpenTarget};
use super::settings::{self, SettingsPage};
use super::*;
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_project as project;

/// What a row opens or runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SearchTarget {
    Command(Command),
    Open(OpenTarget),
    /// A row of the Settings window: its page, and the row's name, which
    /// is scrolled to and highlighted.
    Setting(SettingsPage, &'static str),
    /// A property of a selected object, shown in Properties with its
    /// filter set to the name.
    Property(InstanceId, String),
}

/// A source of rows for universal search.
pub(super) trait SearchProvider {
    fn category(&self) -> Category;

    /// A number that's the same while what [`collect`](Self::collect)
    /// would list is. `None`: list again each time the palette opens (for
    /// rows that are cheap and change with the editor's state, such as
    /// which commands are enabled).
    fn stamp(&self, app: &EditorApp) -> Option<u64>;

    /// Adds this provider's rows to `out`.
    fn collect(&self, app: &EditorApp, ctx: &egui::Context, out: &mut Bucket);
}

/// One provider's rows and what they open, side by side.
#[derive(Default)]
pub(super) struct Bucket {
    pub entries: Vec<Entry>,
    pub targets: Vec<SearchTarget>,
    /// The provider's stamp when these were listed; `None` before.
    listed: Option<Option<u64>>,
}

impl Bucket {
    pub fn push(&mut self, entry: Entry, target: SearchTarget) {
        self.entries.push(entry);
        self.targets.push(target);
    }
}

/// The providers and their rows.
pub(super) struct SearchIndex {
    providers: Vec<Box<dyn SearchProvider>>,
    buckets: Vec<Bucket>,
    /// Goes up whenever a bucket is listed again, so the palette ranks
    /// again only then.
    generation: u64,
    /// How many times each provider listed its rows, for tests.
    #[cfg(test)]
    pub listings: Vec<usize>,
}

impl SearchIndex {
    /// The editor's providers, in the order their rows come when nothing
    /// is typed: commands, tools, settings, scripts, levels, assets, the
    /// selection's properties, then objects.
    pub fn new() -> Self {
        let mut index = Self::empty();
        index.register(Box::new(Commands(Category::Command)));
        index.register(Box::new(Commands(Category::Tool)));
        index.register(Box::new(Settings));
        index.register(Box::new(Scripts));
        index.register(Box::new(Levels));
        index.register(Box::new(Assets));
        index.register(Box::new(Properties));
        index.register(Box::new(Objects));
        index
    }

    /// No providers: what `EditorApp` holds while the real index is out
    /// being refreshed.
    fn empty() -> Self {
        Self {
            providers: Vec::new(),
            buckets: Vec::new(),
            generation: 0,
            #[cfg(test)]
            listings: Vec::new(),
        }
    }

    /// Adds a provider, whose rows show from the next refresh.
    pub fn register(&mut self, provider: Box<dyn SearchProvider>) {
        self.providers.push(provider);
        self.buckets.push(Bucket::default());
        #[cfg(test)]
        self.listings.push(0);
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Every bucket's rows, for ranking.
    pub fn entries(&self) -> Vec<&[Entry]> {
        self.buckets
            .iter()
            .map(|bucket| bucket.entries.as_slice())
            .collect()
    }

    pub fn target(&self, (bucket, index): Hit) -> Option<&SearchTarget> {
        self.buckets.get(bucket)?.targets.get(index)
    }

    /// The rows of `category`'s providers, for tests and Quick Open callers.
    #[cfg(test)]
    pub fn rows(&self, category: Category) -> Vec<(&Entry, &SearchTarget)> {
        self.providers
            .iter()
            .zip(&self.buckets)
            .filter(|(provider, _)| provider.category() == category)
            .flat_map(|(_, bucket)| bucket.entries.iter().zip(&bucket.targets))
            .collect()
    }
}

impl Default for SearchIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// A hash of anything, as a stamp.
pub(super) fn stamp_of(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

impl EditorApp {
    /// Lists again the buckets whose stamp changed, and, when `opening`,
    /// those without one. Cheap when nothing changed: the stamps are a few
    /// counters, and the objects' one adds up their revisions.
    pub(super) fn refresh_search(&mut self, ctx: &egui::Context, opening: bool) {
        self.asset_browser.poll();
        let mut index = std::mem::replace(&mut self.search, SearchIndex::empty());
        for (at, provider) in index.providers.iter().enumerate() {
            let stamp = provider.stamp(self);
            let bucket = &mut index.buckets[at];
            let stale = match (bucket.listed, stamp) {
                (None, _) => true,
                (Some(_), None) => opening,
                (Some(listed), Some(_)) => listed != stamp,
            };
            if !stale {
                continue;
            }
            bucket.entries.clear();
            bucket.targets.clear();
            provider.collect(self, ctx, bucket);
            debug_assert!(
                bucket
                    .entries
                    .iter()
                    .all(|entry| entry.category == provider.category()),
                "a provider's rows are all of its category"
            );
            bucket.listed = Some(stamp);
            index.generation += 1;
            #[cfg(test)]
            {
                index.listings[at] += 1;
            }
        }
        self.search = index;
    }

    /// Opens or runs what a row points at.
    pub(super) fn run_search_target(&mut self, ctx: &egui::Context, target: SearchTarget) {
        match target {
            SearchTarget::Command(command) => self.run_command(ctx, command),
            SearchTarget::Open(target) => self.open_target(ctx, target),
            SearchTarget::Setting(page, name) => {
                self.settings.open = true;
                self.settings.page = page;
                settings::find_setting(ctx, name);
            }
            SearchTarget::Property(id, name) => {
                let world = shown(&self.world, &self.play);
                if !world.contains(id) {
                    return;
                }
                if !self.selection.contains(&id) {
                    self.select_from_viewport(Some(id));
                }
                self.layout.open(Pane::Properties);
                crate::properties::set_filter(ctx, &name);
            }
        }
    }

    /// The palette's keys and window, Quick Open and Find in Scripts, run
    /// before the other shortcuts so their keys reach them first.
    pub(super) fn palette_frame(&mut self, ctx: &egui::Context) {
        use crate::shortcuts::{Action, consume};
        // Shift first: egui counts Ctrl+Shift+P as Ctrl+P too.
        let (commands, find, quick, search) = ctx.input_mut(|input| {
            let commands = consume(input, Action::Palette);
            let find = consume(input, Action::FindInScripts);
            let quick = consume(input, Action::QuickOpen);
            (commands, find, quick, consume(input, Action::Search))
        });
        if commands {
            self.palette.toggle_commands();
        }
        if quick || search {
            self.palette.toggle();
        }
        if find && self.project.is_some() {
            self.find.show_and_focus();
            self.search_scripts();
        }
        if self.palette.open {
            let opening = !self.palette_was_open;
            self.refresh_search(ctx, opening);
            let entries = self.search.entries();
            let picked = self.palette.ui(ctx, &entries, self.search.generation());
            if let Some(hit) = picked
                && let Some(target) = self.search.target(hit).cloned()
            {
                self.run_search_target(ctx, target);
            }
        }
        self.palette_was_open = self.palette.open;
        let can_replace = !self.playing();
        match self.find.ui(ctx, can_replace) {
            Some(FindAction::Search) => self.search_scripts(),
            Some(FindAction::GoTo(hit)) => self.go_to_hit(&hit),
            Some(FindAction::ReplaceAll) => self.replace_all_in_scripts(),
            None => {}
        }
    }
}

/// Menu and ribbon commands (`Category::Command`), or the editor tools
/// among them (`Category::Tool`): [`EditorApp::palette_commands`], with each
/// command's description and synonyms.
struct Commands(Category);

impl SearchProvider for Commands {
    fn category(&self) -> Category {
        self.0
    }

    fn stamp(&self, _: &EditorApp) -> Option<u64> {
        None
    }

    fn collect(&self, app: &EditorApp, ctx: &egui::Context, out: &mut Bucket) {
        for command in app.palette_commands(ctx) {
            let category = command_category(&command.command);
            if category != self.0 {
                continue;
            }
            let mut entry = command.entry.in_category(category);
            if entry.description.is_empty() {
                entry.description = command_description(&command.command);
            }
            if entry.icon.is_empty() {
                entry.icon = command_icon(&command.command, category);
            }
            for synonym in synonyms(&command.title_en, &command.detail_en) {
                if !entry.aliases.iter().any(|alias| alias == synonym) {
                    entry.aliases.push((*synonym).to_owned());
                }
            }
            out.push(entry, SearchTarget::Command(command.command));
        }
    }
}

/// The icon a command's row shows: its tool's or panel's, else one for
/// its kind.
fn command_icon(command: &Command, category: Category) -> &'static str {
    match command {
        Command::Tool(tool) => theme::tool_icon(*tool),
        Command::EditPivot => icons::CROSSHAIR_SIMPLE,
        Command::ResetPivot => icons::ARROW_COUNTER_CLOCKWISE,
        Command::PhysicsDrop => icons::ARROW_LINE_DOWN,
        Command::Anchor => icons::ANCHOR,
        Command::AddParticles(_) | Command::ParticleBurst => {
            theme::class_icon(ClassName::ParticleEmitter)
        }
        Command::RemovePartLights => icons::TRASH,
        Command::PaintSurfaces => icons::PAINT_ROLLER,
        Command::TogglePane(pane) => pane.icon(),
        _ if category == Category::Tool => icons::WRENCH,
        _ => icons::COMMAND,
    }
}

/// Whether `command` is one of the editor's tools rather than a command.
pub(super) fn command_category(command: &Command) -> Category {
    match command {
        Command::Tool(_)
        | Command::EditPivot
        | Command::TerrainTool(_)
        | Command::TerrainStudio
        | Command::ModelStudio
        | Command::TreeStudio
        | Command::DebrisStudio
        | Command::CharacterStudio
        | Command::Scatter
        | Command::Road(_)
        | Command::PlanTool(_)
        | Command::AddPlanRoof
        | Command::PlaceLamp(_)
        | Command::Constraint(_)
        | Command::RibbonTab(_)
        | Command::Mode(_) => Category::Tool,
        Command::TogglePane(pane) if TOOL_PANES.contains(pane) => Category::Tool,
        _ => Category::Command,
    }
}

/// The panels that are tools of their own (editors, studios, monitors),
/// rather than the Explorer, Properties, Console and Assets.
const TOOL_PANES: &[Pane] = &[
    Pane::Animation,
    Pane::Assistant,
    Pane::UiDesigner,
    Pane::Terrain,
    Pane::Scatter,
    Pane::Profiler,
    Pane::PerformanceAdvisor,
    Pane::Mixer,
    Pane::AssetCheck,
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

/// Other words people search for a command by, matched like its name.
/// Keyed by words of the title (or where it lives), so families of
/// commands share them.
fn synonyms(title: &str, detail: &str) -> &'static [&'static str] {
    let has = |word: &str| title.contains(word);
    if has("Delete") {
        &["Remove", "Erase", "Destroy"]
    } else if has("Duplicate") {
        &["Copy", "Clone"]
    } else if has("Rename") {
        &["Name"]
    } else if has("Build Game") {
        // What a beginner says when they want a friend to play it (the
        // game jobs walk, 2026-12-30).
        &[
            "Export",
            "Package",
            "Publish",
            "Release",
            "Share",
            "Send to a friend",
        ]
    } else if title == "Insert Sound" {
        &["Music", "Background music", "Song", "Audio"]
    } else if title == "Insert Moving Platform" {
        &["Platform", "Elevator", "Lift", "Back and forth", "Moving part"]
    } else if title == "Insert Spline Follower" || title == "Insert Mechanism" {
        &["Curved route", "Elevator", "Lift"]
    } else if title == "Insert Damage Zone" {
        &["Lava", "Hurt", "Kill brick", "Health", "Trap"]
    } else if title == "Insert Coin" {
        &["Pickup", "Collect", "Collectible", "Gem", "Money"]
    } else if title == "Insert Counter" {
        &["Score", "Coins collected", "Count", "Points", "Goal"]
    } else if title == "Insert Label" {
        &["Title", "Text on screen"]
    } else if title == "Insert Button" {
        &["Start button"]
    } else if has("Import") {
        &[
            "Load model",
            "Add file",
            "Mesh",
            "Texture",
            "FBX",
            "glTF",
            "OBJ",
        ]
    } else if title == "Play" || title == "Continue" {
        &["Run", "Test", "Start game"]
    } else if title == "Stop" {
        &["End", "Quit game"]
    } else if has("Depot") {
        // Its name before 2026-12-01, and what people look for in it.
        &["Toolbox", "Asset store", "Download"]
    } else if has("Game Console") {
        &["Developer Console", "F9"]
    } else if has("Settings") {
        &["Preferences", "Options", "Config"]
    } else if has("Undo") {
        &["Revert", "Back"]
    } else if has("Save") {
        &["Write", "Store"]
    } else if has("Check Assets") {
        &["Missing files", "Broken references", "Validate"]
    } else if has("Collision Groups") {
        &["Physics", "Layers", "Collide"]
    } else if has("Weld") || has("Constraint") {
        &["Physics", "Joint", "Attach"]
    } else if has("Overlay: Colliders") {
        &["Physics", "Collision"]
    } else if has("Terrain Studio") || title == "Show Terrain Panel" {
        // Where a landscape starts, before the tools that act on parts.
        &["Landscape", "Ground", "Heightmap", "Hill", "Mountain"]
    } else if has("Terrain") {
        &["Ground"]
    } else if has("Floor Plan") && !has("Print") {
        // What a first build is called (fresh-eyes check 2026-12-29).
        &["House", "Building", "Home", "Walls", "Rooms"]
    } else if title == "Insert Character" {
        &["NPC", "Person", "Player character", "Humanoid"]
    } else if has("Material") {
        &["Surface", "Texture", "Shader"]
    } else if has("Animation") {
        &["Animate", "Keyframes", "Clips"]
    } else if has("UI Designer") || detail.contains("Ribbon › UI") {
        &["Interface", "GUI", "HUD"]
    } else if has("Theme") || has("Appearance") {
        // Before Light, so "Theme: Light" isn't found as lighting.
        &["Dark mode", "Light mode", "Colors"]
    } else if detail.contains("Lights & Sky") || has("Light") {
        &["Lighting", "Lamp", "Illumination"]
    } else if has("Profiler") {
        &["Performance", "FPS", "Frame time"]
    } else if has("Version History") || has("Checkpoint") {
        &["Backup", "Restore", "Snapshot"]
    } else {
        &[]
    }
}

/// What `command` does, for the line under the palette's list: the
/// ribbon's own hover words where there are some, else a sentence here.
fn command_description(command: &Command) -> String {
    let text: &str = match command {
        Command::Insert(what) => return crate::explorer::insert_hint(*what),
        Command::InsertScript(class) => crate::explorer::script_hover(*class),
        Command::Solid(action) => action.hover(),
        Command::TerrainTool(tool) => tool.hint(),
        Command::PlanTool(tool) => tool.hint(),
        Command::QuickHouse(index) => super::quick_houses::HOUSES
            .get(*index)
            .map_or("", |house| house.about),
        Command::PlaceLamp(lamp) => lamp.hint(),
        Command::AddPlanRoof => {
            "Add a gable roof over the floor plan's walls. Change its shape and pitch in the Floor Plan panel."
        }
        Command::ViewMode(mode) => mode.hint(),
        Command::PlayIn(mode) => mode.hint(),
        Command::Tool(tool) => return tool_description(*tool),
        Command::EditPivot => tr_key(
            "Move or rotate the selected Part's or Model's pivot point without moving the object.",
        ),
        Command::ResetPivot => tr_key("Put the selected object's pivot back at its center."),
        Command::PhysicsDrop => tr_key(
            "Drop the selected parts with physics: they fall and settle without Play, then \
             Apply keeps where they landed or Discard puts them back.",
        ),
        Command::Anchor => tr_key(
            "Anchor the selected parts so they stay where they are, or let them go when they \
             are all anchored already: unanchored parts fall and collide.",
        ),
        Command::AddParticles(_) => tr_key(
            "Put a ParticleEmitter set up as this kind in each selected part. Fine-tune it in \
             Properties.",
        ),
        Command::RemovePartLights => {
            tr_key("Take every Point, Spot and Rect light out of the selected parts.")
        }
        Command::ParticleBurst => {
            tr_key("Give off 20 particles from each of the selected parts' emitters, to see them.")
        }
        Command::PaintSurfaces => tr_key(
            "Paint other materials onto the selected parts with a brush, blended over their own \
             look. Its layers and settings are in Properties.",
        ),
        Command::NewProject => tr_key("Start a project from a template."),
        Command::OpenProject => tr_key("Open a project folder."),
        Command::Save => tr_key("Save the world, scripts and project files."),
        Command::VersionHistory => {
            tr_key("See the project's saved checkpoints and restore one, or compare it with now.")
        }
        Command::ShareTeamCreate => {
            tr_key("Host a Collaborate session for this project and make an invite link.")
        }
        Command::JoinTeamCreate => {
            tr_key("Join someone's Collaborate session with their invite link.")
        }
        Command::SetUpCollaborate => {
            tr_key("Get Tailscale ready so people anywhere can join your Collaborate sessions.")
        }
        Command::AxcenityAccount => tr_key(
            "Sign in to axcenity.com and sync this project with your account's cloud projects.",
        ),
        Command::SaveCheckpoint => tr_key("Keep a named copy of the project as it is now."),
        Command::BackUpProject => tr_key("Write a zip of the whole project."),
        Command::SaveAsTemplate => {
            tr_key("Keep this project as a template that New Project offers for new ones.")
        }
        Command::Input => tr_key(
            "The project's input map: actions and the keys, buttons and sticks that do them.",
        ),
        Command::CloseProject => tr_key("Close this project and go back to the start screen."),
        Command::Import => {
            tr_key("Bring models, images, sounds or prefabs into the project's assets.")
        }
        Command::MatchPhoto => tr_key(
            "Line up the Scene View with a photo of the site: draw its edges over it and a Camera is put where the photo was taken.",
        ),
        Command::ExportModel => tr_key(
            "Write the selection, a building or the whole world as a .glb or .obj file for other programs, at its real size, with its materials and textures.",
        ),
        Command::ExportQuantities(_) => tr_key(
            "Write the Quantities panel's wall areas, room areas, door and window schedule, stairs and part counts to a file.",
        ),
        Command::PrintFloorPlan => tr_key(
            "Lay the building's floor plans out on paper at a drawing scale, with a title block, north arrow, room areas and the door and window schedule, and save them as PDF or SVG.",
        ),
        Command::ExportPanorama => tr_key(
            "Save the scene all round the editor's camera as one 360° picture, for photo sphere viewers, websites and headsets.",
        ),
        Command::BuildGame(_) => {
            tr_key("Package the game so it runs without the editor, for the chosen computer.")
        }
        Command::BuildProfile(_) => tr_key(
            "Which build profile Build Game uses: cooking, compression and the Game Console.",
        ),
        Command::LoadingScreen(_) | Command::WaitForScript => {
            tr_key("What a built game shows while it loads.")
        }
        Command::DeveloperConsole => {
            tr_key("Let players open the Game Console (F9) in built games.")
        }
        Command::RayTracedByDefault => {
            tr_key("Start built games with hardware ray tracing on GPUs that can ray trace.")
        }
        Command::BuiltGameVr(vr) => vr.meaning(),
        Command::OpenStylesheet => tr_key("Open a UI stylesheet to edit."),
        Command::NewStylesheet => tr_key("Make a new UI stylesheet."),
        Command::CheckAssets => tr_key(
            "Look for missing files, broken references, failed imports and broken dependencies.",
        ),
        Command::OrganizeTexturePacks => tr_key(
            "Move each material's loose texture maps into a folder of their own, one tile each. Shows what moves where first.",
        ),
        Command::PutBackTextureMaps => tr_key(
            "Move texture maps an earlier Organize put in folders back where the project still looks for them. Shows what moves where first.",
        ),
        Command::SetUpAutocomplete => {
            tr_key("Write the files VS Code needs to complete Axcenity's API in your scripts.")
        }
        Command::Settings => {
            tr_key("The editor's appearance, layout, graphics, shortcuts and accessibility.")
        }
        Command::Quit => tr_key("Close the editor."),
        Command::Undo => tr_key("Take back the last change."),
        Command::Redo => tr_key("Make the change Undo took back again."),
        Command::Rename => tr_key("Give what's selected a new name."),
        Command::Duplicate => tr_key("Make a copy of what's selected, next to it."),
        Command::DropToSurface => {
            tr_key("Drop what's selected straight down onto the surface below it.")
        }
        Command::Delete => tr_key("Remove what's selected from the world."),
        Command::Theme(_) | Command::Appearance => tr_key("Change the editor's colors and size."),
        Command::TogglePane(pane) => {
            return tr_args(
                "Show or hide the {panel} panel.",
                &[("panel", &tr(pane.label()))],
            );
        }
        Command::ShowScene => tr_key("Bring the Scene View to the front."),
        Command::ResetLayout => tr_key("Put every panel back where it starts."),
        Command::FoldRightColumn => tr_key(
            "Fold the panels down the right to a strip of tabs: a tab slides its panel out over the \
             Scene, and back when you're done.",
        ),
        Command::LayoutPreset(preset) => return preset.about().to_owned(),
        Command::SavedLayout(name) => {
            return tr_args(
                "Switch to the layout you saved as {name}.",
                &[("name", name)],
            );
        }
        Command::SaveLayout => {
            tr_key("Keep where the panels are now, by name, to switch back to later.")
        }
        Command::LightCones => tr_key("Show every light's cone, not only the selected one's."),
        Command::GameUi => tr_key("Show the game's HUD and menus over the scene while editing."),
        Command::StreamEditing => tr_key(
            "With World streaming on, leave out what's far from the camera while editing, as in Play.",
        ),
        Command::ViewCube => {
            tr_key("The cube in the viewport's corner that turns the camera to a face.")
        }
        Command::WindDial => {
            tr_key("The dial under the view cube that shows and sets the world's wind.")
        }
        Command::ViewportBar => tr_key(
            "The bar at the viewport's top left: camera speed, grid snap, Shaded or Wireframe, FPS.",
        ),
        Command::RayBadge => {
            tr_key("Show or hide the badge saying which ray traced effects are drawing.")
        }
        Command::Grid => tr_key("Lines and distances in units on the ground plate, while editing."),
        Command::MovementGuide => tr_key(
            "While moving, resizing or turning a part: the guide line, snap points and distance.",
        ),
        Command::ViewportSettings => {
            tr_key("Every viewport guide and overlay, with the grid's strength.")
        }
        Command::Overlay(_) => tr_key("Draw a debugging overlay over the viewport."),
        Command::NewRibbonTab => {
            tr_key("Make your own ribbon tab from any of the ribbon's groups.")
        }
        Command::Mode(mode) => return mode.about().to_owned(),
        Command::RibbonTab(tab) => {
            return tr_args(
                "Show the ribbon's {tab} tab.",
                &[("tab", &tr(tab_label(*tab)))],
            );
        }
        Command::Learn => tr_key("Tutorials and notes on each part of the editor."),
        Command::About => tr_key("The editor's version and licenses, and Copy diagnostics."),
        Command::CheckForUpdates => tr_key("Look for a newer Axcenity on your update channel."),
        Command::GraphicsBenchmark => tr_key(
            "Measure how this computer draws the viewport and get recommended editor graphics settings.",
        ),
        Command::RenderMovie => {
            tr_key("Draw the open sequence frame by frame into a video file or a folder of PNGs.")
        }
        Command::AnimatorInspector => tr_key(
            "During Play: the selected Animator's state, blends, layers, tracks, parameters and events, live.",
        ),
        Command::PanicDuringPlay => {
            tr_key("Debug builds only: make Play fail, to test error handling.")
        }
        Command::PauseOnErrors => tr_key(
            "Turn on or off: a script error pauses Play where it happened, with its variables.",
        ),
        Command::Play => {
            tr_key("Run the game in the editor. Changes made while playing are undone by Stop.")
        }
        Command::Run => tr_key(
            "Run the game with no player: Scripts and physics, the fly camera, no character.",
        ),
        Command::Stop => tr_key("Stop the game and go back to editing."),
        Command::Snap(_) => tr_key("Turn one of the Snapping group's switches on or off."),
        Command::CollisionGroups => tr_key("Which groups of parts collide with which."),
        Command::BakeProbes => tr_key("Work out the light probes' lighting again."),
        Command::FillProbes => tr_key(
            "Put a light probe volume around the selected parts or model, spaced to fit 512 probes.",
        ),
        Command::Weld => tr_key("Join the selected parts so they move as one."),
        Command::NewSketch => tr_key(
            "Sketch on a part's face or the ground: click where, then draw lines, Bezier curves, rectangles, circles, polygons and slots. Closed shapes rise into a solid you can push and taper; a shape inside another is a hole. Everything stays editable until you Bake it.",
        ),
        Command::Pull => tr_key(
            "Pull a flat face out or push it in: a part's side, the top or a side of a sketch solid, or a flat sketch shape. Drag it, or click it and click again where it should go; type a distance and press Enter for an exact one. Ctrl makes a new solid from the face instead. A shape drawn on a part, pushed in, cuts into it.",
        ),
        Command::Draw(tool) => {
            use crate::viewport::sketch::SketchTool;
            match tool {
                SketchTool::Line => tr_key(
                    "Draw a shape point by point on any face or the ground. Click the first point again, double-click or press Enter to close it.",
                ),
                SketchTool::Rectangle => tr_key(
                    "Draw a rectangle on any face or the ground, corner to corner. Type 3,4 and press Enter for an exact size.",
                ),
                SketchTool::Circle => tr_key(
                    "Draw a circle on any face or the ground, from the middle out. Type a radius and press Enter for an exact one.",
                ),
                _ => tr_key(
                    "Draw an arch on any face or the ground: from one end to the other, then click how far it bulges.",
                ),
            }
        }
        Command::Guide(crate::viewport::guide_tool::GuideToolKind::Line) => tr_key(
            "Drag from an edge for a guide line along it, or from a corner for a guide point. Type a distance and press Enter for an exact one.",
        ),
        Command::Guide(crate::viewport::guide_tool::GuideToolKind::Angle) => tr_key(
            "Click a corner, then click again to set the angle from its edge, or type degrees and press Enter.",
        ),
        Command::DeleteGuides => tr_key("Take every guide line and point away, as one undo step."),
        Command::Road(preset) => super::roads::preset_hint(*preset),
        Command::Flip(_) => tr_key(
            "Mirror the selected parts left to right, upside down or front to back, about the middle of the selection.",
        ),
        Command::Offset => tr_key(
            "Draw a face's outline moved in or out by the same distance all round: a frame round a window, a border on a floor. Drag on the face, or type a distance and press Enter.",
        ),
        Command::Measure => tr_key(
            "Click points in the Scene View to measure the distance between them and the length of the path through them; click the first point again for the area inside. Also gives the selected parts' volume and surface area.",
        ),
        Command::AddPin => tr_key(
            "Leave a review note: a pin above the selected object, about it, or where the view is centered. Pins are saved with the world and shown only while editing.",
        ),
        Command::KeepDimensions => tr_key(
            "Keep the Measure tool's path as dimension lines that stay in the scene, each labeled with its length.",
        ),
        Command::Phases => tr_key(
            "Renovation phases: mark the selection Existing, Demolish or New, and show the building as it is, what comes down, or as it will be.",
        ),
        Command::InsertReviewKit => tr_key(
            "Add a Review panel for Play and built games: it lists the pins (click one to walk to it) and switches the design options, for everyone when the game is hosted.",
        ),
        Command::Section => tr_key(
            "Cut the Scene View open to see inside: everything above a height is cut away, like a plan drawing, or only what's inside a box is kept. Walls and floors the cut goes through are filled solid, and clicks go through what's cut away.",
        ),
        Command::CheckOverlaps => tr_key(
            "List the parts that go into each other, in the selection or, with nothing selected, the whole Workspace, deepest first. Click a pair to pick and look at both.",
        ),
        Command::MakeDrivable => tr_key(
            "Turn the selected car or truck Model (with separate Wheel parts) into a ready-to-drive vehicle.",
        ),
        Command::VehicleKind(_) => tr_key("Insert a city bus, ready to drive."),
        Command::TransitLine(_) => tr_key(
            "Make a line, then click stations in the Scene View in the order it calls at them.",
        ),
        Command::MetroTrain => tr_key("Insert a metro train, on the railway selected if one is."),
        Command::FerryRoute => tr_key(
            "Make a ferry route: click the ferry, click the slip across the water, press Play.",
        ),
        Command::EnvironmentPreset(_) => tr_key(
            "Set the time of day, the air, the clouds, the weather and the wind together (one \
             undo step).",
        ),
        Command::SceneSettings => tr_key(
            "Select nothing and show Properties: the time of day, the sun, the weather and the \
             environment presets.",
        ),
        Command::PlaceShelf(_) => tr_key(
            "Show pictures of these pieces in the Place panel: click one, then click in the Scene to place it.",
        ),
        Command::Constraint(Some(_)) => tr_key("Pick two surfaces to join with this constraint."),
        Command::Constraint(None) => tr_key("Stop picking surfaces for a constraint."),
        Command::InsertControls => tr_key("Add an on-screen controls menu for touch and gamepad."),
        Command::InsertGameMenu => {
            tr_key("Add the templates' pause menu with settings, players, save and leave.")
        }
        Command::TerrainStudio => tr_key("Sculpt, paint and generate terrain."),
        Command::Scatter => tr_key(
            "Paint a mix of plants, props and models onto terrain, each with its size, share and collide.",
        ),
        Command::ModelStudio => {
            tr_key("Make and edit models: meshes, UVs, painting, sculpting and rigs.")
        }
        // (a species with a street size says what its full size costs, as
        // Insert ▸ Nature does)
        Command::InsertTree(species)
            if axcenity_procedural::tree::TreeRecipe::street_size(*species).is_some() =>
        {
            return format!(
                "{} {}",
                species.description(),
                tr(
                    "A grown tree is costly to draw: a street lined with them can take 7 to 9 ms more of each frame than the same street of smaller trees. For streets, use the street size."
                )
            );
        }
        Command::InsertTree(species) => return species.description().to_owned(),
        Command::InsertStreetTree(_) => tr_key(
            "A younger, smaller tree for a street: about half as tall, its crown lifted clear of the cars and people under it.",
        ),
        Command::InsertDebris(kind) => return tr(kind.description()).to_owned(),
        Command::GrowIvy(style) => return tr(style.description()).to_owned(),
        Command::MakeHedge(look) => {
            return tr(super::hedge::look_description(*look)).to_owned();
        }
        Command::GrowEdgeWeeds(amount) => {
            return tr(super::edge_weeds::description(*amount)).to_owned();
        }
        Command::InsertStreetPiece(piece) => {
            return axcenity_procedural::street_kit::KIT
                .iter()
                .find(|p| p.name == *piece)
                .map(|p| tr(p.about).to_owned())
                .unwrap_or_default();
        }
        Command::DebrisPalette(environment) => return tr(environment.description()).to_owned(),
        Command::InsertWearDecal(decal) => return tr(decal.description()).to_owned(),
        Command::NewWearDecalLook => tr_key(
            "Every wear decal is made at random: this makes the selected ones again with \
             a different look, where they are. Undo brings the old look back.",
        ),
        Command::RoadWearPalette => tr_key(
            "Make a scatter palette of cracks, patches, tire marks and stains, and open \
             the Scatter panel: paint them onto the terrain with Paint decals.",
        ),
        Command::SwitchDebris(_) => tr_key(
            "Turn every rock and stick in the scene, on the terrain and in your scatter palettes into the same piece made for this environment. Undo puts them back.",
        ),
        Command::DebrisStudio => tr_key(
            "Shape a rock or piece of wood with a few sliders and a live preview. Every copy in the scene changes with it.",
        ),
        Command::TreeStudio => tr_key(
            "Shape trees: species, size, branches, bark, leaves and their color, with a live preview.",
        ),
        Command::CharacterStudio => tr_key(
            "Change how the selected character looks: body, clothes, hair and face. Done brings it back here as one undo step.",
        ),
        Command::PluginButton { .. } => tr_key("A button a plugin added."),
        Command::PluginAction { .. } => tr_key("A command a plugin added."),
        Command::Search => {
            tr_key("Find anything: commands, tools, objects, assets, scripts, levels and settings.")
        }
        Command::FindInScripts => tr_key("Search every script for some text, and replace it."),
        Command::UpdateScripts => {
            tr_key("Change the old names in every script to the names Axcenity uses now.")
        }
    };
    tr(text).to_owned()
}

fn tab_label(tab: BuiltInTab) -> &'static str {
    tab.label()
}

/// What a transform or build tool does.
fn tool_description(tool: Tool) -> String {
    let text = match tool {
        Tool::Select => tr_key("Click to select. Drag to select everything in a box."),
        Tool::Move => tr_key("Drag the arrows to move what's selected along an axis."),
        Tool::Scale => tr_key("Drag the handles to resize what's selected."),
        Tool::Rotate => tr_key("Drag the rings to turn what's selected."),
        Tool::Transform => tr_key("Move, resize and rotate handles together."),
        Tool::Paint => tr_key("Click parts to paint them the picked color."),
        Tool::Material => tr_key("Click parts to give them the picked material."),
        Tool::Lighting => tr_key("Click in the Scene view to place a light."),
        Tool::Angular => tr_key("Place copies of a part at an angle around a point."),
    };
    let text = tr(text);
    match tool.key() {
        Some(key) => tr_args(
            "{text} Key: {key}.",
            &[("text", &text), ("key", &key.name())],
        ),
        None => text.to_owned(),
    }
}

/// The Settings window's rows ([`settings::SEARCHABLE`]).
struct Settings;

impl SearchProvider for Settings {
    fn category(&self) -> Category {
        Category::Setting
    }

    fn stamp(&self, app: &EditorApp) -> Option<u64> {
        // Built again in another language.
        let language = axcenity_locale::current_index() as u64;
        Some(u64::from(app.rebuilds.source.is_some()) | language << 1)
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        for row in settings::SEARCHABLE {
            if row.page == SettingsPage::Engine && app.rebuilds.source.is_none() {
                continue;
            }
            let mut entry = Entry::new(
                format!("setting {}", row.name),
                tr(row.name),
                format!("{} › {}", tr("Settings"), row.page.label()),
            )
            .in_category(Category::Setting);
            // The English name finds it in any language.
            entry.aliases = std::iter::once(row.name)
                .filter(|name| tr(name) != *name)
                .chain(row.aliases.iter().copied())
                .map(str::to_owned)
                .collect();
            entry.description = tr(row.description).to_owned();
            entry.icon = row.page.icon();
            out.push(entry, SearchTarget::Setting(row.page, row.name));
        }
    }
}

/// The project's scripts.
struct Scripts;

impl SearchProvider for Scripts {
    fn category(&self) -> Category {
        Category::Script
    }

    fn stamp(&self, app: &EditorApp) -> Option<u64> {
        let paths: Vec<&str> = app
            .project
            .iter()
            .flat_map(|project| {
                project
                    .scripts
                    .iter()
                    .map(|script| script.path.as_str())
                    .chain(project.object_files.keys().map(String::as_str))
            })
            .collect();
        Some(stamp_of((&app.project.as_ref().map(|p| &p.folder), paths)))
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        let Some(project) = &app.project else {
            return;
        };
        for script in &project.scripts {
            let class = project::script_class(&script.path);
            let mut entry = Entry::new(
                format!("script {}", script.path),
                project::script_name(&script.path),
                &script.path,
            )
            .in_category(Category::Script);
            entry.icon = theme::class_icon(class);
            entry.description = tr_args("A {class}. Opens in its own tab.", &[("class", &class)]);
            out.push(
                entry,
                SearchTarget::Open(OpenTarget::Script(script.path.clone())),
            );
        }
        // The code of scripts inside objects (G2), once per file.
        for path in project.object_files.keys() {
            if project::is_block_script(path) {
                continue;
            }
            let class = project::script_class(path);
            let mut entry = Entry::new(format!("script {path}"), project::script_name(path), path)
                .in_category(Category::Script);
            entry.icon = theme::class_icon(class);
            entry.description = tr_args(
                "The code of a {class} inside an object. Opens in its own tab.",
                &[("class", &class)],
            );
            out.push(entry, SearchTarget::Open(OpenTarget::Script(path.clone())));
        }
    }
}

/// The project's levels. Read from disk when the palette opens.
struct Levels;

impl SearchProvider for Levels {
    fn category(&self) -> Category {
        Category::Level
    }

    fn stamp(&self, _: &EditorApp) -> Option<u64> {
        None
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        let Some(project) = &app.project else {
            return;
        };
        let start = project.start_level.clone();
        let mut entry = Entry::new(format!("level {start}"), &start, tr("Level (start)"))
            .in_category(Category::Level);
        entry.icon = icons::MAP_TRIFOLD;
        entry.description =
            tr("The level the game starts in. Opening it asks to save first.").to_owned();
        out.push(entry, SearchTarget::Open(OpenTarget::Level(None)));
        for name in project::level_names(&project.folder) {
            if name == start {
                continue;
            }
            let mut entry = Entry::new(format!("level {name}"), &name, tr("Level"))
                .in_category(Category::Level);
            entry.icon = icons::MAP_TRIFOLD;
            entry.description = tr("Opening a level asks to save first.").to_owned();
            out.push(entry, SearchTarget::Open(OpenTarget::Level(Some(name))));
        }
    }
}

/// The Assets panel's files: the project's and the global assets it
/// hasn't got, as its scan last found them (no second walk of the disk).
struct Assets;

impl SearchProvider for Assets {
    fn category(&self) -> Category {
        Category::Asset
    }

    fn stamp(&self, app: &EditorApp) -> Option<u64> {
        // Built again in another language too.
        let language = axcenity_locale::current_index() as u64;
        Some(app.asset_browser.generation() ^ language << 56)
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        for asset in app.asset_browser.listed() {
            if project::is_model_part(&asset.path) {
                continue;
            }
            let kind = asset.kind.label();
            let file = asset.path.rsplit('/').next().unwrap_or(&asset.path);
            let mut entry = Entry::new(format!("asset {}", asset.path), file, &asset.path)
                .in_category(Category::Asset);
            entry.icon = asset.kind.icon();
            // Its kind is another name for it, so "texture" or "sound"
            // lists every one.
            entry.aliases.push(format!("{kind} {}", asset.name));
            entry.description = if app.asset_browser.is_global(&asset.path)
                && !app.asset_browser.is_local(&asset.path)
            {
                tr_args(
                    "{kind}, from the global assets. Shows it in the Assets panel.",
                    &[("kind", &tr(kind))],
                )
            } else {
                tr_args(
                    "{kind}. Shows it in the Assets panel, or opens it in its tab.",
                    &[("kind", &tr(kind))],
                )
            };
            out.push(
                entry,
                SearchTarget::Open(OpenTarget::Asset(asset.path.clone())),
            );
        }
    }
}

/// The properties of what's selected (the last selected, as Properties
/// shows), so "transparency" goes straight to the field.
struct Properties;

impl SearchProvider for Properties {
    fn category(&self) -> Category {
        Category::Property
    }

    fn stamp(&self, app: &EditorApp) -> Option<u64> {
        let world = shown(&app.world, &app.play);
        let selected = app.selection.last().copied();
        let revision = selected
            .and_then(|id| world.get(id))
            .map(|instance| instance.revision_without_motion());
        Some(stamp_of((selected, revision, app.play.is_some())))
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        let world = shown(&app.world, &app.play);
        let Some(&id) = app.selection.last() else {
            return;
        };
        let Some(instance) = world.get(id) else {
            return;
        };
        let class = instance.class();
        for section in crate::properties::sections(instance) {
            for (name, _) in &section.properties {
                let mut entry = Entry::new(
                    format!("property {name}"),
                    *name,
                    format!("{} › {}", instance.name(), section.title),
                )
                .in_category(Category::Property);
                entry.icon = icons::SLIDERS_HORIZONTAL;
                entry.description = crate::properties::description(class, name)
                    .unwrap_or(tr("Shows it in Properties."))
                    .to_owned();
                out.push(entry, SearchTarget::Property(id, (*name).to_owned()));
            }
        }
    }
}

/// Every Instance in the world shown (the session's during Play).
struct Objects;

impl SearchProvider for Objects {
    fn category(&self) -> Category {
        Category::Object
    }

    /// The tree's structure version (creating, deleting and moving), and
    /// the sum of every Instance's revision without motion (renaming):
    /// revisions only go up, so the sum changes whenever one does.
    fn stamp(&self, app: &EditorApp) -> Option<u64> {
        let world = shown(&app.world, &app.play);
        let revisions = world
            .descendants_iter(world.root())
            .filter_map(|id| world.get(id))
            .fold(0u64, |sum, instance| {
                sum.wrapping_add(instance.revision_without_motion())
            });
        Some(stamp_of((
            std::ptr::from_ref(world) as usize,
            app.play.is_some(),
            world.structure_version(),
            revisions,
        )))
    }

    fn collect(&self, app: &EditorApp, _: &egui::Context, out: &mut Bucket) {
        let world = shown(&app.world, &app.play);
        for id in world.descendants_iter(world.root()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            let path = world.full_name(id).unwrap_or_default();
            let class = instance.class();
            let mut entry = Entry::new(
                format!("instance {path}"),
                instance.name(),
                format!("{class} · {path}"),
            )
            .in_category(Category::Object);
            entry.icon = theme::class_icon(class);
            entry.description = tr("Selects it and shows it in the Explorer.").to_owned();
            out.push(entry, SearchTarget::Open(OpenTarget::Instance(id)));
        }
    }
}
