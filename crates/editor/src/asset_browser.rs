//! The Assets panel: the project's asset files (models, prefabs, images,
//! textures, sounds and particle textures) and the built-in props, as tiles
//! to drag into the viewport.
//!
//! Files are found by walking the project's `assets` folder, again every
//! couple of seconds while the panel is shown, so files copied in by other
//! programs turn up without reopening the project. What a file is comes
//! from its extension and folder:
//!
//! - `.gltf`, `.glb` and `.fbx` are models, `*.prefab.json` prefabs, and
//!   `.wav`, `.ogg`, `.mp3` and `.flac` sounds.
//! - Images are particle textures in `assets/particles`, textures in
//!   `assets/textures` or beside a model in `assets/models`, and UI images
//!   anywhere else. A `*.texture.json` file is one texture set; the images
//!   in its folder are not listed on their own.
//!
//! By default the grid is in a section for each source the assets came
//! from (built-in, made in Axcenity, imported, each Toolbox source, global
//! assets; `origin.rs`), each holding its model folders and files, and a
//! material made from a texture set right after the set. The Source menu
//! shows one source, or turns the sections off. Sections fold.
//!
//! Dragging a tile sets an egui drag-and-drop payload ([`AssetPayload`]);
//! the app places it where it's let go over the viewport. Double-clicking a
//! tile places it at the camera's focus point.

use axcenity_locale::{tr, tr_args};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use axcenity_core::FoliageSource;
use eframe::egui;

use crate::dialog::{self, Button, Enter, Kind, Tone};
use crate::global_assets;
use crate::props::PROPS;
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets;
pub use axcenity_editor_tools::asset_entry::{AssetEntry, AssetKind, AssetPayload, TexturePick};

mod folder_view;
pub mod look;
pub mod objects;
pub mod origin;
pub mod packages;
mod panel;
pub mod pictures;
mod rescan;
mod scan;
pub mod thumbnails;

use origin::{Origin, Origins};
use packages::{Shown, grouped, shown};
pub use scan::{display_name, kind_of, loose_images, scan};
use thumbnails::{ThumbnailKind, Thumbnails};

/// Where prefabs are saved, in the project folder.
pub const PREFABS_FOLDER: &str = "assets/prefabs";
pub const PREFAB_SUFFIX: &str = ".prefab.json";
/// Where imported UI images and particle textures go.
pub const IMAGES_FOLDER: &str = "assets/images";
pub const PARTICLES_FOLDER: &str = "assets/particles";
/// Where effect assets go (roadmap R17.3): prefabs of ParticleEmitters and
/// what's around them, listed under Particles as well as Prefabs.
pub const EFFECTS_FOLDER: &str = "assets/effects";

/// Whether the asset at `path` is an effect: a prefab in [`EFFECTS_FOLDER`].
pub fn is_effect(path: &str) -> bool {
    path.to_lowercase().ends_with(PREFAB_SUFFIX) && path.starts_with(&format!("{EFFECTS_FOLDER}/"))
}
/// How often the folder is walked again while the panel is shown.
const RESCAN: Duration = Duration::from_secs(2);
/// How big the tiles are (the S, M and L beside Search assets), kept
/// across runs in egui's memory under [`TILE_SIZE_MEMORY`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl TileSize {
    const ALL: [TileSize; 3] = [TileSize::Small, TileSize::Medium, TileSize::Large];

    /// The side of a tile's picture.
    fn picture(self) -> f32 {
        match self {
            TileSize::Small => 44.0,
            TileSize::Medium => 60.0,
            TileSize::Large => 96.0,
        }
    }

    /// A whole tile: the picture with a margin, and two lines of name.
    fn tile(self) -> egui::Vec2 {
        let picture = self.picture();
        egui::vec2(picture + 24.0, picture + 36.0)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Where egui's memory keeps [`TileSize`] (its index) between runs.
const TILE_SIZE_MEMORY: &str = "asset tile size";
/// Where egui's memory keeps [`SourceLayout`] (its index) between runs.
const SOURCE_LAYOUT_MEMORY: &str = "asset source layout";

/// How the Assets panel organizes asset sources (`Built-in`, `Made in Axcenity`,
/// `Imported`, Toolbox sources, `Global assets`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceLayout {
    /// Quick filter tabs across the top for one-click source switching.
    #[default]
    Tabbed,
    /// Stacked linear list of collapsible sections, one per source.
    List,
}

impl SourceLayout {
    const ALL: [SourceLayout; 2] = [SourceLayout::Tabbed, SourceLayout::List];

    fn index(self) -> usize {
        self as usize
    }
}
/// The largest a picture is shown when its tile is hovered.
const HOVER_PICTURE: f32 = 192.0;
/// Narrower than this, the panel lists its assets instead of tiling them,
/// unless the tiles are Large (to look at models in a side column).
const LIST_BELOW: f32 = 360.0;
const LIST_ROW: f32 = 30.0;
const LIST_PICTURE: f32 = 24.0;
/// From this width the chips, Source menu, search and buttons share one row.
const ONE_ROW_FROM: f32 = 1300.0;
/// The S, M and L tile sizes' width, kept from the search in a narrow column.
const TILE_SIZE_CONTROL: f32 = 92.0;
/// From this width the buttons sit beside the search.
const BUTTONS_BESIDE_FROM: f32 = 520.0;

/// What a click on a tile picks, instead of selecting it.
#[derive(Clone, Debug, PartialEq)]
pub enum Picking {
    /// The Scatter pane's palette, while it's adding from Assets: a click
    /// on a prop or model adds it.
    Scatter(Vec<FoliageSource>),
    /// The models the selected SplineMesh or SplineScatter uses (Phase
    /// 74): a click on a model uses it (or, for a scatter, takes it out).
    SplineModels(Vec<String>),
    /// What the selected ScatterRule places (procedural worlds PW1), as
    /// its `Models` entries: a click on a prop or model adds it or takes
    /// it out.
    ScatterModels(Vec<String>),
    /// The pictures the Scatter pane's palette lays as decals, while it's
    /// adding them from Assets: a click on an image or texture adds it.
    ScatterDecals(Vec<String>),
}

impl Picking {
    /// Whether a click on `entry` picks it.
    fn takes(&self, entry: &AssetEntry) -> bool {
        match self {
            Picking::Scatter(_) | Picking::ScatterModels(_) => scatters(entry),
            Picking::SplineModels(_) => entry.kind == AssetKind::Model,
            Picking::ScatterDecals(_) => {
                matches!(entry.kind, AssetKind::Image | AssetKind::Texture)
            }
        }
    }

    /// Whether `entry` is what's picked now, to highlight it.
    fn has(&self, entry: &AssetEntry) -> bool {
        match self {
            Picking::Scatter(sources) => {
                sources.iter().any(|source| foliage_matches(source, entry))
            }
            Picking::SplineModels(models) => {
                entry.kind == AssetKind::Model && models.contains(&entry.path)
            }
            Picking::ScatterModels(entries) => entry.foliage_source().is_some_and(|source| {
                entries.contains(&axcenity_procedural::terrain_scatter::entry(&source))
            }),
            Picking::ScatterDecals(textures) => {
                matches!(entry.kind, AssetKind::Image | AssetKind::Texture)
                    && textures.contains(&entry.path)
            }
        }
    }

    fn hover(&self) -> &'static str {
        match self {
            Picking::Scatter(_) => tr("Click to add this to the scatter palette."),
            Picking::SplineModels(_) => tr("Click to use this model along the selected spline."),
            Picking::ScatterModels(_) => tr(
                "Click to have the selected scatter rule place this (click again to take it out).",
            ),
            Picking::ScatterDecals(_) => {
                tr("Click to add this picture to the scatter palette's decals.")
            }
        }
    }
}

/// Whether the Scatter pane and scatter rules take `entry`: a model or a
/// prop, but not the built-in block Tree prop (a ball on a stick next to
/// Tree Studio's grown trees, which are models in `assets/trees/`).
fn scatters(entry: &AssetEntry) -> bool {
    match entry.kind {
        AssetKind::Model => true,
        AssetKind::Prop => {
            entry.foliage_source() != Some(FoliageSource::Prop(axcenity_core::FoliageProp::Tree))
        }
        _ => false,
    }
}

fn foliage_matches(source: &FoliageSource, entry: &AssetEntry) -> bool {
    match (source, entry.kind) {
        (FoliageSource::Prop(prop), AssetKind::Prop) => prop.label() == entry.path,
        (FoliageSource::Model(path), AssetKind::Model) => path == &entry.path,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    All,
    Props,
    Models,
    Prefabs,
    Images,
    Textures,
    Audio,
    Particles,
    Animations,
    Skies,
    /// The global assets, of any kind.
    Global,
}

impl Category {
    const ALL: [Category; 11] = [
        Category::All,
        Category::Props,
        Category::Models,
        Category::Prefabs,
        Category::Images,
        Category::Textures,
        Category::Audio,
        Category::Particles,
        Category::Animations,
        Category::Skies,
        Category::Global,
    ];

    fn label(self) -> &'static str {
        match self {
            Category::All => tr("All"),
            Category::Props => tr("Props"),
            Category::Models => tr("Models"),
            Category::Prefabs => tr("Prefabs"),
            Category::Images => tr("Images"),
            Category::Textures => tr("Textures"),
            Category::Audio => tr("Audio"),
            Category::Particles => tr("Particles"),
            Category::Animations => tr("Animations"),
            Category::Skies => tr("Skies"),
            Category::Global => tr("Global"),
        }
    }

    fn holds(self, kind: AssetKind) -> bool {
        match self {
            Category::All => true,
            Category::Props => kind == AssetKind::Prop,
            Category::Models => kind == AssetKind::Model,
            Category::Prefabs => kind == AssetKind::Prefab,
            Category::Images => kind == AssetKind::Image,
            Category::Textures => matches!(
                kind,
                AssetKind::Texture | AssetKind::TextureSet | AssetKind::Material
            ),
            Category::Audio => kind == AssetKind::Audio,
            Category::Particles => kind == AssetKind::Particle,
            Category::Animations => {
                matches!(
                    kind,
                    AssetKind::Animation | AssetKind::Controller | AssetKind::Sequence
                )
            }
            Category::Skies => kind == AssetKind::Sky,
            // Which files are global is the path's, checked by the panel.
            Category::Global => kind != AssetKind::Prop,
        }
    }

    /// Where files imported while this category is shown go, for images.
    pub fn image_folder(self) -> &'static str {
        match self {
            Category::Textures => axcenity_assets::PROJECT_TEXTURES_FOLDER,
            Category::Particles => PARTICLES_FOLDER,
            _ => IMAGES_FOLDER,
        }
    }

    /// The root folder under `assets/` where custom subfolders for this
    /// category live.
    pub fn base_folder(self) -> &'static str {
        match self {
            Category::Textures => axcenity_assets::PROJECT_TEXTURES_FOLDER,
            Category::Images => IMAGES_FOLDER,
            Category::Models => "assets/models",
            Category::Prefabs => "assets/prefabs",
            Category::Audio => "assets/audio",
            Category::Particles => PARTICLES_FOLDER,
            Category::Animations => "assets/animations",
            Category::Skies => "assets/sky",
            Category::All | Category::Props | Category::Global => "assets",
        }
    }

    /// Whether this category's row of custom folders lists `dir` (a
    /// project-relative folder under `assets/`).
    pub fn lists_folder(self, dir: &str) -> bool {
        match self {
            Category::All => true,
            Category::Textures => {
                dir.starts_with("assets/textures/") || dir.starts_with("assets/materials/")
            }
            _ => dir.starts_with(&format!("{}/", self.base_folder())),
        }
    }
}

/// What the panel asks the app to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserAction {
    /// Show the Toolbox tab.
    OpenToolbox,
    /// Place this at the camera's focus point (a double-click).
    Place(AssetEntry),
    /// A click while [`Picking`]: add this to the Scatter pane's palette,
    /// or use it along the selected SplineMesh or SplineScatter.
    Pick(AssetEntry),
    /// Copy files into the project; images go in this folder.
    Import { image_folder: &'static str },
    /// Save the selection as a prefab.
    SavePrefab,
    /// Rename the prefab file at `path` to `name` (already checked).
    RenamePrefab { path: String, name: String },
    /// Copy the prefab file at `path`.
    DuplicatePrefab { path: String },
    /// Make a variant of the prefab at `path` (Phase 49).
    NewVariant { path: String },
    /// Make the prefab at `path` fit the face it's dropped on, or not.
    PrefabFits { path: String, fits: bool },
    /// Delete these project files (assets' own files, already confirmed),
    /// as one undo step named after `name`.
    DeleteAssets { name: String, files: Vec<String> },
    /// Export these files (and what they need) as an asset package named `name`.
    ExportPackage { name: String, paths: Vec<String> },
    /// Open the material file at this path in the Material tab.
    EditMaterial(String),
    /// Open the model file at this path in the Model Studio.
    EditModel(String),
    /// Open the recipe the tree model at this path was grown from in the
    /// Tree Studio.
    EditTree(String),
    /// Open the `.glb` at this path in Blender (R15.4).
    EditInBlender(String),
    /// List what uses the asset at this path (Phase 70).
    FindReferences(String),
    /// Show the model or prefab at this path in the Object Viewer (CW5.2).
    View(String),
    /// Rename or move the asset at `from` to `to`, with every reference.
    RenameAsset { from: String, to: String },
    /// Ask to move each material's loose maps into a folder of their own,
    /// with a texture set, pointing everything that uses them at the new
    /// places (`app/organize.rs`).
    OrganizeTexturePacks,
    /// Ask to put maps an earlier Organize moved back where the project
    /// still looks for them.
    PutBackTextureMaps,
    /// Give the texture file at `path` the import preset `preset` (R12);
    /// `None` takes away its own pick, so its folder's applies.
    SetImportPreset {
        path: String,
        preset: Option<String>,
    },
    /// Work out which of these project files nothing uses, for the Unused
    /// filter ([`AssetBrowser::set_unused`]).
    FindUnused(Vec<String>),
    /// A line for Output. `error` is a failure.
    Notice { error: bool, text: String },
    /// A plugin's menu item (`plugin:AddAssetAction`) was picked for the
    /// project asset at `path`.
    PluginAction {
        plugin: usize,
        action: u64,
        path: String,
    },
}

/// A question the panel is asking about an asset.
enum AssetDialog {
    /// Rename the prefab at `path`.
    Rename {
        path: String,
        name: String,
        error: Option<String>,
    },
    /// Rename or move the asset at `from`; `to` is the path being typed.
    Move { from: String, to: String },
    /// Create a new custom subfolder under `parent` (project-relative).
    NewFolder {
        parent: String,
        name: String,
        error: Option<String>,
    },
    /// Delete `files`, the own files of the assets called `name`. `global`
    /// when one of them is a global asset, whose library copy stays.
    Delete {
        name: String,
        files: Vec<String>,
        global: bool,
    },
}

/// A downloaded asset library: what it's called, where its files are, and
/// its pictures' thumbnails.
struct LibraryFolder {
    name: String,
    folder: PathBuf,
    thumbnails: Thumbnails,
}

#[derive(Default)]
pub struct AssetBrowser {
    category: Category,
    search: String,
    folder: Option<PathBuf>,
    files: Vec<AssetEntry>,
    /// When the last scan began; `None` asks for one at once.
    scanned_at: Option<Instant>,
    /// The scan every [`RESCAN`] being read on its thread, if one is.
    pending_scan: Option<std::sync::mpsc::Receiver<rescan::DiskScan>>,
    thumbnails: Thumbnails,
    dialog: Option<AssetDialog>,
    /// The imported model's folder shown (by its name), if one is open.
    open_package: Option<String>,
    /// Custom subfolders scanned under `assets/` (project-relative, `/`-separated).
    custom_folders: Vec<String>,
    /// The custom subfolder currently being browsed, if any.
    open_custom_folder: Option<String>,
    /// The paths of the assets picked with a click (Ctrl or Cmd adds),
    /// for Export Package….
    picked: Vec<String>,
    /// The global assets' folder (see `global_assets.rs`), if there is one.
    library: Option<PathBuf>,
    /// The global assets this project hasn't got, scanned with `files`.
    shared: Vec<AssetEntry>,
    /// The paths of `files` and of every global asset, in lower case.
    local_paths: HashSet<String>,
    global_paths: HashSet<String>,
    global_thumbnails: Thumbnails,
    /// The downloaded asset libraries (`asset_libraries.rs`), listed after
    /// the global assets.
    libraries: Vec<LibraryFolder>,
    /// Which of `libraries` each of `shared` came from, by its path in
    /// lower case (a global asset's isn't here).
    shared_from: HashMap<String, usize>,
    /// The Unused chip: only assets nothing uses.
    unused_only: bool,
    /// The project files nothing uses, as the app last worked out; `None`
    /// until it has (or after a change).
    unused: Option<HashSet<String>>,
    /// Goes up each time the listed files change (a scan that found
    /// something new, renamed or gone, or another project), so universal
    /// search lists them again only then (`app/search.rs`).
    generation: u64,
    /// Where the project's Toolbox assets came from
    /// (`.axcenity/asset-sources.json`), read with each scan.
    sources: axcenity_toolbox::provenance::Snapshot,
    /// Where every listed asset came from, worked out again when the files
    /// or `sources` change.
    origins: Origins,
    /// The Source menu: only the assets from here.
    source_filter: Option<Origin>,
    /// Work out `origins` on the next scan even if no file changed (a
    /// material file was edited).
    origins_stale: bool,
    /// The Source menu's "Group by source" is off: one grid, as before.
    flat: bool,
    /// Quick source filter tabs vs stacked linear sections per source.
    source_layout: SourceLayout,
    /// The sections folded shut.
    folded: HashSet<Origin>,
    /// How many materials' maps lie loose in the project (a download's
    /// `_diff`, `_nor_gl`… side by side), for the Organize row; worked out
    /// with each scan that finds a change.
    loose_packs: usize,
    /// How many maps an earlier Organize moved while the project still
    /// looks for them in their old place, for the Put Back row; the app
    /// works it out (`EditorApp::check_put_back`).
    put_back: usize,
    /// Running plugins' items for the right-click menu
    /// (`plugin:AddAssetAction`), each with its plugin's place in the
    /// editor's list; the app sets them each frame.
    pub plugin_actions: Vec<(usize, axcenity_plugins::AssetAction)>,
    /// How big the tiles are.
    tile_size: TileSize,
    /// This person's favorite and hidden folders (`folder_view.rs`).
    folder_view: folder_view::FolderView,
    /// Show hidden: the hidden folders show again, dimmed.
    show_hidden: bool,
    /// Pictures of the 3D assets' tiles (`pictures.rs`).
    pictures: pictures::Pictures,
    /// The live view in a 3D tile's tooltip and the Quick Look window
    /// (`look.rs`).
    look: look::Look,
    /// The editor's GPU, which the app sets each frame: `None` without
    /// the wgpu renderer (tests), when tiles keep their icons.
    pub render_state: Option<eframe::egui_wgpu::RenderState>,
    /// The objects of model files that hold several, and which are
    /// unfolded into tiles of their own (`objects.rs`).
    objects: objects::Objects,
}

impl AssetBrowser {
    /// Forgets the old project's files, for a newly opened (or closed) one.
    pub fn open(&mut self, folder: Option<&Path>) {
        self.folder = folder.map(Path::to_owned);
        self.files.clear();
        self.shared.clear();
        self.generation += 1;
        self.thumbnails.open(folder);
        self.pictures.open(folder);
        self.scanned_at = None;
        self.dialog = None;
        self.open_package = None;
        self.open_custom_folder = None;
        self.show_hidden = false;
        self.objects.clear();
        self.load_folder_view();
    }

    /// Uses the global assets in `library` (`None` for none), in every
    /// project from now on.
    pub fn set_library(&mut self, library: Option<PathBuf>) {
        self.global_thumbnails.open(library.as_deref());
        self.library = library;
        self.scanned_at = None;
    }

    /// Lists the assets of these downloaded asset libraries (each a name
    /// and its folder, laid out like a project) in every project.
    pub fn set_asset_libraries(&mut self, libraries: Vec<(String, PathBuf)>) {
        self.libraries = libraries
            .into_iter()
            .map(|(name, folder)| {
                let mut thumbnails = Thumbnails::default();
                thumbnails.open(Some(&folder));
                LibraryFolder {
                    name,
                    folder,
                    thumbnails,
                }
            })
            .collect();
        self.scanned_at = None;
    }

    /// The name of the asset library the asset at `path` would be copied
    /// from, if it's one of a library's the project hasn't got.
    pub fn library_of(&self, path: &str) -> Option<&str> {
        let index = self
            .shared_from
            .get(&objects::file_of(path).to_lowercase())?;
        self.libraries
            .get(*index)
            .map(|library| library.name.as_str())
    }

    /// The downloaded asset libraries' folders, each with its name.
    pub fn library_folders(&self) -> impl Iterator<Item = (&str, &Path)> {
        self.libraries
            .iter()
            .map(|library| (library.name.as_str(), library.folder.as_path()))
    }

    /// The assets listed from the asset library in `folder` that the
    /// project hasn't got (nor the global assets): what it would still
    /// copy in.
    pub fn shared_in(&self, folder: &Path) -> Vec<AssetEntry> {
        let Some(index) = self
            .libraries
            .iter()
            .position(|library| library.folder == folder)
        else {
            return Vec::new();
        };
        self.shared
            .iter()
            .filter(|entry| self.shared_from.get(&entry.path.to_lowercase()) == Some(&index))
            .cloned()
            .collect()
    }

    /// Where the asset at `path` came from and its licence, for its
    /// tooltip: "From Poly Haven · CC0 · by Rob Tuytel".
    pub fn source_line(&self, path: &str) -> Option<String> {
        use axcenity_toolbox::{license, provenance};
        let record = self.sources.source_of(path)?;
        let mut line = tr_args(
            "From {source} · {licence}",
            &[
                ("source", &(provenance::source_name(&record.provider))),
                (
                    "licence",
                    &(license::display(&record.license, &record.license_version)),
                ),
            ],
        );
        if !record.authors.is_empty() {
            line.push_str(&tr_args(
                " · by {authors}",
                &[("authors", &(record.authors.join(", ")))],
            ));
        }
        if let Some(why) = license::commercial_block(&record.license) {
            line.push_str(&format!("\n{why}"));
        }
        Some(line)
    }

    /// Walks the folder again on the next frame the panel is shown.
    pub fn refresh(&mut self) {
        self.scanned_at = None;
        self.unused = None;
    }

    /// Shows the asset at `path` (Quick Open): every category, searched
    /// for its path, and picked.
    pub fn reveal(&mut self, path: &str) {
        self.category = Category::All;
        self.unused_only = false;
        self.open_package = None;
        self.search = path.to_owned();
        self.picked = vec![path.to_owned()];
    }

    /// The paths picked now.
    #[cfg(test)]
    pub fn picked(&self) -> &[String] {
        &self.picked
    }

    /// How many maps Put Back… would move, for its row.
    pub fn set_put_back(&mut self, count: usize) {
        self.put_back = count;
    }

    /// How many maps the Put Back row offers to move.
    #[cfg(test)]
    pub fn put_back_count(&self) -> usize {
        self.put_back
    }

    /// The files nothing uses, for the Unused filter.
    pub fn set_unused(&mut self, unused: Vec<String>) {
        self.unused = Some(unused.into_iter().collect());
    }

    /// The files the Unused filter shows, in path order.
    #[cfg(test)]
    pub fn unused_paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = self.unused.iter().flatten().cloned().collect();
        paths.sort();
        paths
    }

    /// The file at `path` changed on disk: list it again, with a new
    /// thumbnail.
    pub fn file_changed(&mut self, path: &str) {
        self.thumbnails.forget(path);
        self.pictures.forget(path);
        self.objects.changed(path);
        self.origins_stale = true;
        self.refresh();
    }

    /// Every tile: the props, then the project's files in path order, then
    /// the global assets it hasn't got.
    pub fn entries(&mut self) -> Vec<AssetEntry> {
        self.rescan_if_due();
        let props = PROPS.iter().map(|prop| AssetEntry {
            kind: AssetKind::Prop,
            path: prop.name.to_owned(),
            name: prop.name.to_owned(),
        });
        props.chain(self.files_and_shared()).collect()
    }

    /// The project's own files (not the global assets it hasn't got), its
    /// model folders, every asset's origin and its Toolbox sources, scanned
    /// again if it's time: what the Downloaded / Imported Assets tab lists.
    pub fn project_assets(
        &mut self,
    ) -> (
        Vec<AssetEntry>,
        Vec<packages::Package>,
        Origins,
        axcenity_toolbox::provenance::Snapshot,
    ) {
        self.rescan_if_due();
        (
            self.files.clone(),
            packages::packages(&self.files),
            self.origins.clone(),
            self.sources.clone(),
        )
    }

    fn files_and_shared(&self) -> Vec<AssetEntry> {
        self.files.iter().chain(&self.shared).cloned().collect()
    }

    /// Scans the folders again if it's time (every couple of seconds, or
    /// after [`refresh`](Self::refresh)), whether or not the panel shows.
    pub fn poll(&mut self) {
        self.rescan_if_due();
    }

    /// The project's files, then the global assets it hasn't got, as last
    /// scanned (no built-in props).
    pub fn listed(&self) -> impl Iterator<Item = &AssetEntry> {
        self.files.iter().chain(&self.shared)
    }

    /// Changes whenever [`listed`](Self::listed) does.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// True if the library has the asset at `path`.
    pub fn is_global(&self, path: &str) -> bool {
        self.global_paths.contains(&path.to_lowercase())
    }

    /// True if the project has the asset at `path`.
    pub fn is_local(&self, path: &str) -> bool {
        self.local_paths.contains(&path.to_lowercase())
    }

    /// Makes the asset at `path` global (copied into the library, with what
    /// it needs) or local again (its files deleted from the library). Says
    /// what was done, for Output.
    pub fn set_global(&mut self, path: &str, global: bool) -> Result<String, String> {
        let (Some(project), Some(library)) = (&self.folder, &self.library) else {
            return Err("global assets need a project open and a folder for them".to_owned());
        };
        let name = display_name(path);
        let text = if global {
            let copied = global_assets::make_global(project, library, path)?;
            if copied == 1 {
                tr_args(
                    "{name} is a global asset now, in every project (1 file).",
                    &[("name", &name)],
                )
            } else {
                tr_args(
                    "{name} is a global asset now, in every project ({copied} files).",
                    &[("name", &name), ("copied", &copied)],
                )
            }
        } else {
            global_assets::remove(library, path)?;
            tr_args(
                "{name} is no longer a global asset. Projects that used it keep their own copy.",
                &[("name", &name)],
            )
        };
        self.refresh();
        Ok(text)
    }

    /// Copies the global asset at `path`, and what it needs, into the
    /// project if it's missing there, before it's used. Returns how many
    /// files were copied (0 for an asset the project already has).
    pub fn use_here(&mut self, path: &str) -> Result<usize, String> {
        let Some(project) = &self.folder else {
            return Ok(0);
        };
        // One object of a file (`file.glb#Object`) needs the whole file.
        let path = objects::file_of(path);
        // A global asset first, then the asset library it's listed from.
        let from_library = self
            .shared_from
            .get(&path.to_lowercase())
            .and_then(|index| self.libraries.get(*index))
            .map(|library| &library.folder);
        let library = match &self.library {
            Some(global) if global_assets::is_global(global, path) => global,
            _ => match from_library {
                Some(folder) => folder,
                None => return Ok(0),
            },
        };
        let copied = global_assets::use_in(library, project, path)?;
        if copied > 0 {
            self.refresh();
        }
        Ok(copied)
    }

    /// The thumbnail of `entry`'s picture: the project's file, or the
    /// library's for a global asset the project hasn't got.
    fn thumbnail_of(
        &mut self,
        ctx: &egui::Context,
        entry: &AssetEntry,
    ) -> Option<egui::TextureHandle> {
        let kind = match entry.kind {
            AssetKind::TextureSet => ThumbnailKind::TextureSet,
            AssetKind::Material => ThumbnailKind::Material,
            _ => ThumbnailKind::Image,
        };
        if self.is_local(&entry.path) {
            self.thumbnails.get(ctx, &entry.path, kind)
        } else if let Some(&index) = self.shared_from.get(&entry.path.to_lowercase())
            && let Some(library) = self.libraries.get_mut(index)
        {
            library.thumbnails.get(ctx, &entry.path, kind)
        } else {
            self.global_thumbnails.get(ctx, &entry.path, kind)
        }
    }

    /// A tile for each object of the model file `entry` when they're
    /// unfolded (`objects.rs`), else none.
    fn unfolded_objects(&mut self, entry: &AssetEntry) -> Vec<AssetEntry> {
        if entry.kind != AssetKind::Model || !self.objects.is_unfolded(&entry.path) {
            return Vec::new();
        }
        let Some(root) = self.root_of(entry) else {
            return Vec::new();
        };
        self.objects
            .of(self.generation, &root.join(&entry.path), &entry.path)
            .iter()
            .map(|object| AssetEntry {
                kind: AssetKind::Model,
                path: object.path.clone(),
                name: object.name.clone(),
            })
            .collect()
    }

    /// The folder the asset `entry` is read from: the project's, an asset
    /// library's or the global assets'. Empty for a built-in prop.
    fn root_of(&self, entry: &AssetEntry) -> Option<PathBuf> {
        if entry.kind == AssetKind::Prop {
            return Some(PathBuf::new());
        }
        // An object's tile (`file.glb#Object`) is read from its file's folder.
        let file = objects::file_of(&entry.path);
        if self.is_local(file) {
            self.folder.clone()
        } else if let Some(&index) = self.shared_from.get(&file.to_lowercase()) {
            self.libraries
                .get(index)
                .map(|library| library.folder.clone())
        } else {
            self.library.clone()
        }
    }

    /// The picture of a 3D asset's tile, drawn as it looks
    /// (`pictures.rs`), asking for it the first time.
    fn picture_of(
        &mut self,
        ctx: &egui::Context,
        entry: &AssetEntry,
    ) -> Option<egui::TextureHandle> {
        let root = self.root_of(entry)?;
        let gpu = self.render_state.as_ref().map(|state| pictures::Gpu {
            device: state.device.clone(),
            queue: state.queue.clone(),
        });
        self.pictures
            .get(ctx, gpu.as_ref(), &root, &entry.path, entry.kind)
    }

    /// The picture of the street kit piece `piece`, drawn as it looks and
    /// cached in the project with the Assets panel's (`pictures.rs`), asked
    /// for the first time: for the Place panel's tiles. `None` until it's
    /// there, without a project, or with no GPU.
    pub fn piece_picture(
        &mut self,
        ctx: &egui::Context,
        piece: &str,
    ) -> Option<egui::TextureHandle> {
        let gpu = self.render_state.as_ref().map(|state| pictures::Gpu {
            device: state.device.clone(),
            queue: state.queue.clone(),
        });
        let path = look::piece_path(piece);
        self.pictures
            .get(ctx, gpu.as_ref(), Path::new(""), &path, AssetKind::Prop)
    }

    /// Why the street kit piece `piece` has no picture, once it couldn't
    /// be drawn.
    pub fn piece_picture_failed(&self, piece: &str) -> Option<&str> {
        self.pictures
            .failed(Path::new(""), &look::piece_path(piece))
    }

    /// Takes in the pictures drawn since the last frame (for a panel other
    /// than Assets that shows them, which may be open on its own).
    pub fn poll_pictures(&mut self, ctx: &egui::Context) {
        self.pictures.poll(ctx);
    }

    /// The street kit piece `piece` (called `name`) live and turning, in
    /// a tooltip: false, with nothing drawn, while its view isn't ready
    /// (the tooltip shows its picture instead) or with no GPU.
    pub fn piece_hover_view(&mut self, ui: &mut egui::Ui, piece: &str, name: &str) -> bool {
        let Some(render_state) = self.render_state.clone() else {
            return false;
        };
        let shown = look::Shown {
            root: PathBuf::new(),
            path: look::piece_path(piece),
            kind: AssetKind::Prop,
            name: name.to_owned(),
        };
        let fit = self.pictures.fit(&shown.root, &shown.path);
        self.look.set_fit(fit);
        self.look.show(ui.ctx(), &render_state, &shown);
        if !self.look.ready_to_draw() {
            return false;
        }
        self.look.hover_view(ui, &render_state);
        true
    }

    /// The project's model or prefab at `path` live and turning, in a
    /// tooltip (the Place panel's Furniture): false, with nothing drawn,
    /// while its view isn't ready or with no GPU.
    pub fn asset_hover_view(&mut self, ui: &mut egui::Ui, path: &str) -> bool {
        let Some(render_state) = self.render_state.clone() else {
            return false;
        };
        let Some(shown) = self
            .listed()
            .find(|entry| entry.path == path)
            .cloned()
            .and_then(|entry| self.look_at(&entry))
        else {
            return false;
        };
        let fit = self.pictures.fit(&shown.root, &shown.path);
        self.look.set_fit(fit);
        self.look.show(ui.ctx(), &render_state, &shown);
        if !self.look.ready_to_draw() {
            return false;
        }
        self.look.hover_view(ui, &render_state);
        true
    }

    /// The picture of the model at `path` (the project's, an asset
    /// library's or a global one), drawn as it looks, asked for the first
    /// time: for pickers outside the panel. `None` until it's there.
    pub fn model_picture(
        &mut self,
        ctx: &egui::Context,
        path: &str,
    ) -> Option<egui::TextureHandle> {
        self.pictures.poll(ctx);
        let entry = self.listed().find(|entry| entry.path == path)?.clone();
        self.picture_of(ctx, &entry)
    }

    /// Why a 3D asset's tile has no picture, once it was tried and
    /// couldn't be drawn (a model that doesn't load).
    fn picture_failed(&self, entry: &AssetEntry) -> Option<String> {
        let root = self.root_of(entry)?;
        self.pictures.failed(&root, &entry.path).map(str::to_owned)
    }

    /// `entry` as the live view names it.
    fn look_at(&self, entry: &AssetEntry) -> Option<look::Shown> {
        Some(look::Shown {
            root: self.root_of(entry)?,
            path: entry.path.clone(),
            kind: entry.kind,
            name: entry.name.clone(),
        })
    }

    /// Opens Quick Look on the model `file` from outside the project (a
    /// Depot download in the asset library), read from its own folder.
    pub fn quick_look_file(&mut self, file: &Path, name: &str) {
        let (Some(root), Some(path)) = (file.parent(), file.file_name()) else {
            return;
        };
        self.look.open_quick(look::Shown {
            root: root.to_owned(),
            path: path.to_string_lossy().into_owned(),
            kind: AssetKind::Model,
            name: name.to_owned(),
        });
    }

    /// The Quick Look window, while it's open; the app draws it each frame
    /// (it stays when the Assets tab is hidden). Space with nothing typed
    /// closes it, unless the mouse is on a 3D tile, which took Space first.
    pub fn quick_look_window(&mut self, ctx: &egui::Context) {
        if !self.look.quick_open() {
            return;
        }
        if !ctx.egui_wants_keyboard_input()
            && ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Space))
        {
            self.look.close_quick();
        }
        let render_state = self.render_state.clone();
        let fit = self
            .look
            .quick_shown()
            .and_then(|shown| self.pictures.fit(&shown.root, &shown.path));
        self.look.set_fit(fit);
        self.look.quick_window(ctx, render_state.as_ref());
    }

    /// Opens Quick Look on `entry` (or closes it if it shows `entry`).
    pub fn quick_look(&mut self, entry: &AssetEntry) {
        if let Some(shown) = self.look_at(entry) {
            self.look.toggle_quick(shown);
        }
    }

    /// The project's texture sets and textures (and the global ones), sets
    /// first, each with its thumbnail once it has been read (asked for here
    /// the first time). For pickers outside the panel, such as a terrain
    /// layer's.
    pub fn textures(&mut self, ctx: &egui::Context) -> Vec<TexturePick> {
        self.rescan_if_due();
        self.thumbnails.poll(ctx);
        self.global_thumbnails.poll(ctx);
        let mut picks: Vec<TexturePick> = self
            .files_and_shared()
            .into_iter()
            .filter(|entry| matches!(entry.kind, AssetKind::Texture | AssetKind::TextureSet))
            .map(|entry| TexturePick {
                thumbnail: self.thumbnail_of(ctx, &entry),
                entry,
            })
            .collect();
        // A stable sort keeps path order within sets and within textures.
        picks.sort_by_key(|pick| pick.entry.kind != AssetKind::TextureSet);
        picks
    }

    /// The project's own material files, each with its thumbnail once it
    /// has been read (asked for here the first time): what the material
    /// picker (`app/material_picker.rs`) shows as This project.
    pub fn materials(&mut self, ctx: &egui::Context) -> Vec<TexturePick> {
        self.rescan_if_due();
        self.thumbnails.poll(ctx);
        let entries: Vec<AssetEntry> = self
            .files
            .iter()
            .filter(|entry| entry.kind == AssetKind::Material)
            .cloned()
            .collect();
        entries
            .into_iter()
            .map(|entry| TexturePick {
                thumbnail: self
                    .thumbnails
                    .get(ctx, &entry.path, ThumbnailKind::Material),
                entry,
            })
            .collect()
    }

    /// The project's own pictures, images then textures, each with its
    /// thumbnail once it has been read: what the UI Designer's Image picker
    /// offers. Global ones aren't listed, since they'd need copying in first.
    pub fn pictures(&mut self, ctx: &egui::Context) -> Vec<TexturePick> {
        self.rescan_if_due();
        self.thumbnails.poll(ctx);
        let entries: Vec<AssetEntry> = self
            .files
            .iter()
            .filter(|entry| matches!(entry.kind, AssetKind::Image | AssetKind::Texture))
            .cloned()
            .collect();
        let mut picks: Vec<TexturePick> = entries
            .into_iter()
            .map(|entry| TexturePick {
                thumbnail: self.thumbnails.get(ctx, &entry.path, ThumbnailKind::Image),
                entry,
            })
            .collect();
        picks.sort_by_key(|pick| pick.entry.kind != AssetKind::Image);
        picks
    }

    /// The thumbnail of the image at `path` (a project path), asked for
    /// the first time; `None` until it has been read.
    pub fn thumbnail(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        self.thumbnails.poll(ctx);
        self.thumbnails.get(ctx, path, ThumbnailKind::Image)
    }

    /// The folders a scan reads now.
    fn scan_of(&self) -> rescan::ScanOf {
        rescan::ScanOf {
            folder: self.folder.clone(),
            library: self.library.clone(),
            libraries: self
                .libraries
                .iter()
                .map(|library| library.folder.clone())
                .collect(),
        }
    }

    /// Scans the folders again every [`RESCAN`], on a thread of its own
    /// (`rescan.rs`), and at once when asked (`scanned_at` is `None`: the
    /// first time, or after the editor changed files itself).
    fn rescan_if_due(&mut self) {
        let of = self.scan_of();
        if self.scanned_at.is_none() {
            // What a scan already on its way read is older than this one.
            self.pending_scan = None;
            self.scanned_at = Some(Instant::now());
            self.take_scan(of.read());
            return;
        }
        if let Some(scan) = rescan::take(&mut self.pending_scan) {
            if scan.of == of {
                self.take_scan(scan);
            }
            return;
        }
        if self.pending_scan.is_some() || self.scanned_at.is_some_and(|at| at.elapsed() < RESCAN) {
            return;
        }
        self.scanned_at = Some(Instant::now());
        match of.clone().read_in_background() {
            Some(pending) => self.pending_scan = Some(pending),
            None => self.take_scan(of.read()),
        }
    }

    /// Lists what a scan found.
    fn take_scan(&mut self, scan: rescan::DiskScan) {
        let rescan::DiskScan {
            of: _,
            files,
            sources,
            global,
            libraries,
            custom_folders,
        } = scan;
        let old_shared = std::mem::take(&mut self.shared);
        let files_changed = files != self.files;
        self.files = files;
        let sources_changed = sources != self.sources;
        self.sources = sources;
        let lower = |entries: &[AssetEntry]| -> HashSet<String> {
            entries
                .iter()
                .map(|entry| entry.path.to_lowercase())
                .collect()
        };
        self.local_paths = lower(&self.files);
        self.global_paths = lower(&global);
        self.shared = global
            .into_iter()
            .filter(|entry| !self.local_paths.contains(&entry.path.to_lowercase()))
            .collect();
        // Then each asset library's, each asset once: the project's own
        // copy, else the global one, else the first library's.
        self.shared_from.clear();
        for (index, entries) in libraries.into_iter().enumerate() {
            for entry in entries {
                let lower = entry.path.to_lowercase();
                if self.local_paths.contains(&lower)
                    || self.global_paths.contains(&lower)
                    || self.shared_from.contains_key(&lower)
                {
                    continue;
                }
                self.shared_from.insert(lower, index);
                self.shared.push(entry);
            }
        }
        if files_changed || old_shared != self.shared {
            self.generation += 1;
        }
        if files_changed {
            self.loose_packs = match &self.folder {
                Some(folder) => {
                    axcenity_assets::plan_pack_folders(folder, &loose_images(&self.files)).len()
                }
                None => 0,
            };
        }
        if files_changed || sources_changed || old_shared != self.shared || self.origins_stale {
            self.origins_stale = false;
            let packages = packages::packages(&self.files_and_shared());
            let libraries = &self.libraries;
            let shared_from = &self.shared_from;
            let shared_origin = |path: &str| match shared_from.get(&path.to_lowercase()) {
                Some(&index) => Origin::Library(libraries[index].name.clone()),
                None => Origin::Global,
            };
            self.origins = Origins::work_out(
                self.folder.as_deref(),
                &self.files,
                &self.shared,
                &shared_origin,
                &packages,
                &self.sources,
            );
        }
        self.custom_folders = custom_folders;
        self.thumbnails.forget_missing();
        self.global_thumbnails.forget_missing();
        for library in &mut self.libraries {
            library.thumbnails.forget_missing();
        }
    }
}

/// Scans subdirectories under `assets/` (relative, `/`-separated, sorted) so
/// custom folders in Textures, Materials, and other tabs show up even when
/// empty.
fn scan_custom_folders(project: &Path) -> Vec<String> {
    let root = project.join("assets");
    if !root.is_dir() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut stack = vec![(root, "assets".to_owned())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let child_rel = format!("{rel}/{name}");
            // Skip the built-in category root directories themselves; only
            // list user-created subfolders inside them (or custom top-level
            // folders under `assets/`).
            let is_builtin_root = matches!(
                child_rel.as_str(),
                "assets/textures"
                    | "assets/materials"
                    | "assets/images"
                    | "assets/models"
                    | "assets/prefabs"
                    | "assets/audio"
                    | "assets/particles"
                    | "assets/animations"
                    | "assets/sky"
            );
            if !is_builtin_root {
                found.push(child_rel.clone());
            }
            stack.push((path, child_rel));
        }
    }
    found.sort();
    found
}

fn uv() -> egui::Rect {
    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0))
}

pub fn icon_of(entry: &AssetEntry) -> &'static str {
    entry.prop().map_or(entry.kind.icon(), |prop| prop.icon)
}

/// What a tile's right-click menu asked for.
pub(super) enum ItemMenu {
    FindReferences {
        path: String,
    },
    /// A plugin's item (`plugin:AddAssetAction`).
    Plugin {
        plugin: usize,
        action: u64,
        path: String,
    },
    ImportPreset {
        path: String,
        preset: Option<String>,
    },
    View {
        path: String,
    },
    /// Rename or move a project asset (not a prefab, which has its own).
    Move {
        path: String,
    },
    /// Make the asset at `path` global, or local again.
    Global {
        path: String,
        global: bool,
    },
    Rename {
        path: String,
        name: String,
    },
    Duplicate {
        path: String,
    },
    NewVariant {
        path: String,
    },
    /// Tick or untick a prefab's **Fits the face it's dropped on**.
    FitsFace {
        path: String,
        fits: bool,
    },
    /// Delete the assets at `paths` (called `name`), once confirmed.
    Delete {
        name: String,
        paths: Vec<String>,
    },
    /// Export these files as an asset package named `name`.
    ExportPackage {
        name: String,
        paths: Vec<String>,
    },
    EditMaterial {
        path: String,
    },
    EditModel {
        path: String,
    },
    EditTree {
        path: String,
    },
    EditInBlender {
        path: String,
    },
}

/// The Export Package… item of a right-click menu, for the asset `name`
/// or, with several `paths`, the picked assets.
pub(super) fn export_package_button(
    ui: &mut egui::Ui,
    name: &str,
    paths: &[String],
) -> Option<ItemMenu> {
    let label = match paths.len() {
        1 => tr("Export Package…").to_owned(),
        n => tr_args("Export Package… ({n} assets)", &[("n", &n)]),
    };
    let clicked = ui
        .button(theme::with_icon(icons::PACKAGE, &label))
        .on_hover_text(tr(
            "Save it, and every file it needs, as one .axpkg file to import into another project.",
        ))
        .clicked();
    clicked.then(|| {
        ui.close();
        ItemMenu::ExportPackage {
            name: if paths.len() == 1 {
                name.to_owned()
            } else {
                "Package".to_owned()
            },
            paths: paths.to_vec(),
        }
    })
}

/// The Delete… item of a right-click menu, for the asset `name` or, with
/// several `paths`, the picked assets. It asks before deleting.
pub(super) fn delete_button(ui: &mut egui::Ui, name: &str, paths: &[String]) -> Option<ItemMenu> {
    let label = match paths.len() {
        0 => return None,
        1 => tr("Delete…").to_owned(),
        n => tr_args("Delete… ({n} assets)", &[("n", &n)]),
    };
    let clicked = ui
        .button(theme::with_icon(icons::TRASH, &label))
        .on_hover_text(tr(
            "Delete its files from the project. Undo puts them back.",
        ))
        .clicked();
    clicked.then(|| {
        ui.close();
        ItemMenu::Delete {
            name: if paths.len() == 1 {
                name.to_owned()
            } else {
                tr_args("{count} assets", &[("count", &paths.len())])
            },
            paths: paths.to_vec(),
        }
    })
}

/// What a tile is (MESH, TEX, PREFAB…, [`AssetKind::badge`]) in a small
/// pill at the bottom left of its picture, in the kind's colour.
pub(super) fn kind_badge(ui: &egui::Ui, picture: egui::Rect, kind: AssetKind) {
    let palette = theme::palette(ui.ctx());
    let color = kind.color(ui.visuals());
    let galley = ui.painter().layout_no_wrap(
        kind.badge().to_owned(),
        egui::FontId::new(theme::type_scale::MICRO, theme::medium_family()),
        color,
    );
    let pill = egui::Rect::from_min_size(
        picture.left_bottom() + egui::vec2(3.0, -galley.size().y - 5.0),
        galley.size() + egui::vec2(6.0, 2.0),
    );
    let painter = ui.painter();
    painter.rect(
        pill,
        3.0,
        palette.elevated.gamma_multiply(0.92),
        egui::Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill.min + egui::vec2(3.0, 1.0), galley, color);
}

/// How many objects a model file holds, at the bottom right of its
/// picture: a button of its own (`id`), true when clicked, so the tile's
/// click still places the whole file. `open` while they're unfolded.
pub(super) fn objects_badge(
    ui: &egui::Ui,
    picture: egui::Rect,
    id: egui::Id,
    count: usize,
    open: bool,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let caret = if open {
        icons::CARET_LEFT
    } else {
        icons::CARET_RIGHT
    };
    let font = egui::FontId::new(theme::type_scale::MICRO, theme::medium_family());
    let text = format!("{} {count} {caret}", icons::STACK);
    let galley = ui.painter().layout_no_wrap(text, font, palette.text_strong);
    let pill = egui::Rect::from_min_size(
        picture.right_bottom() - galley.size() - egui::vec2(9.0, 7.0),
        galley.size() + egui::vec2(6.0, 2.0),
    );
    let response = ui.interact(pill.expand(2.0), id, egui::Sense::click());
    let hover = if open {
        tr("Fold its objects away again.")
    } else {
        tr("Show a tile for each of its objects, to place one on its own.")
    };
    let response = response.on_hover_text(tr_args(
        "{hover}\n{count} objects in this file. A click on the tile itself places them all.",
        &[("hover", &hover), ("count", &count.to_string())],
    ));
    let (fill, stroke) = if response.hovered() || open {
        (palette.accent, palette.accent)
    } else {
        (palette.elevated.gamma_multiply(0.92), palette.text_weak)
    };
    let text_color = if response.hovered() || open {
        palette.on_accent
    } else {
        palette.text_strong
    };
    let painter = ui.painter();
    painter.rect(
        pill,
        3.0,
        fill,
        egui::Stroke::new(1.0_f32, stroke),
        egui::StrokeKind::Inside,
    );
    painter.galley(pill.min + egui::vec2(3.0, 1.0), galley, text_color);
    response.clicked()
}

/// A warning sign at the top left of a 3D asset's picture when it
/// couldn't be drawn, so a model that doesn't load doesn't look like one
/// whose picture is still on its way.
pub(super) fn broken_badge(ui: &egui::Ui, picture: egui::Rect) {
    let palette = theme::palette(ui.ctx());
    let radius = (picture.width() * 0.17).max(6.0);
    let center = picture.left_top() + egui::vec2(radius + 1.0, radius + 1.0);
    let painter = ui.painter();
    painter.circle_filled(center, radius, palette.warning);
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        icons::WARNING,
        egui::FontId::proportional(radius * 1.3),
        palette.elevated,
    );
}

/// A globe at the top right of a global asset's picture.
pub(super) fn global_badge(ui: &egui::Ui, picture: egui::Rect) {
    let palette = theme::palette(ui.ctx());
    let radius = (picture.width() * 0.17).max(6.0);
    let center = picture.right_top() + egui::vec2(-radius - 1.0, radius + 1.0);
    let painter = ui.painter();
    painter.circle_filled(center, radius, palette.accent);
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        icons::GLOBE,
        egui::FontId::proportional(radius * 1.5),
        palette.on_accent,
    );
}

/// Why `name` can't replace the prefab at `path`, if it can't. The `Ok`
/// name is trimmed.
fn check_prefab_rename(folder: Option<&Path>, path: &str, name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a prefab needs a name".to_owned());
    }
    if prefab_file_stem(name) != name {
        return Err("use only letters, digits, spaces, - and _".to_owned());
    }
    let parent = path
        .rsplit_once('/')
        .map_or(PREFABS_FOLDER, |(parent, _)| parent);
    let new_path = format!("{parent}/{name}{PREFAB_SUFFIX}");
    if new_path == path {
        return Ok(name.to_owned());
    }
    let differs_in_case_only = new_path.eq_ignore_ascii_case(path);
    if !differs_in_case_only && folder.is_some_and(|folder| folder.join(&new_path).exists()) {
        return Err(format!("there's already a prefab called {name}"));
    }
    Ok(name.to_owned())
}

/// A file name for a prefab called `name`: letters, digits, spaces, `-`
/// and `_` are kept, anything else becomes `_`.
pub fn prefab_file_stem(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    match cleaned.trim() {
        "" => "Prefab".to_owned(),
        stem => stem.to_owned(),
    }
}

/// Whether an asset matches the panel's search (already lower case): every
/// word of it is in the asset's path or kind, so "sound door" finds
/// `assets/sounds/door.ogg` and "texture" every texture.
fn search_matches(entry: &AssetEntry, search: &str) -> bool {
    let text = format!("{} {}", entry.kind.label(), entry.path).to_lowercase();
    search.split_whitespace().all(|word| text.contains(word))
}

#[cfg(test)]
mod tests;
