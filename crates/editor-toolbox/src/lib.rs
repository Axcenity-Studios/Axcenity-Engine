//! The Toolbox tab: find assets on ambientCG, Poly Haven and Openverse,
//! keep them in the central asset directory, and get them into the project
//! through the editor's own paths (a texture set, a sky, a sound, or a
//! model through the Import dialog).
//!
//! The tab sits beside Assets and Console (the Assets panel's Toolbox
//! button opens it). Kind tabs pick Textures, Skies, Models or Sounds; the
//! view menu shows search results or the library's own lists (favourites,
//! recently used, everything downloaded, what this project uses, a
//! collection). Clicking a card opens its details drawer: who made it, its
//! licence in plain words, its packages and sizes, whether it's in the
//! library or the project, and Get, Favourite, Add to collection, Copy
//! credit line and, for textures, Make material.
//!
//! Textures and skies search every source that has them at once ("All
//! sources", the default): each source is asked on its own thread, the
//! answers are interleaved so no source buries another, a result already
//! shown is not shown twice, and a source that fails or times out is named
//! above the results while the others' still show. Each card says where it
//! came from, and source chips narrow the results without searching again.
//!
//! The Sounds tab shows a licence notice above its results: Openverse
//! gathers sounds from many sites under many licences, so each card keeps
//! its own licence and the notice says to check it before use.
//!
//! Searches need a network connection. Results show as soon as the sources
//! answer; their previews arrive afterwards, fetched by a few threads at
//! once, and are kept for the panel's life. A download runs on its own
//! thread: a package is fetched once into the central asset directory
//! (verified, and recorded with its source and licence in the metadata
//! database) and copied into each project from there, so a second project
//! gets it without downloading. Cancelling leaves the project as it was.
//! Every install is recorded in the database and the project's
//! `.axcenity/asset-sources.json` (`install.rs`), which Build Game's
//! `CREDITS.txt` and the Assets panel's tooltips read.

use axcenity_locale::{tr, tr_args};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axcenity_assets::{
    AUDIO_EXTENSIONS, PROJECT_AUDIO_FOLDER, PROJECT_SKY_FOLDER, PROJECT_TEXTURES_FOLDER,
    TEXTURE_EXTENSIONS, TEXTURE_SET_SUFFIX, texture_set_from_files, write_texture_set,
};
use axcenity_core::{InstanceId, Vector3};
use axcenity_toolbox::ambientcg::AMBIENTCG;
use axcenity_toolbox::db::{self, Database, Install};
use axcenity_toolbox::directory::{self, AssetDirectory};
use axcenity_toolbox::download::Fetcher;
use axcenity_toolbox::http::{self, Http};
use axcenity_toolbox::variants::{self, Choice};
use axcenity_toolbox::{
    AssetRecord, AssetSource, Kind, Package, Query, SearchPage, SourceError, Variant, files,
    license, provenance,
};
use eframe::egui;

use axcenity_editor_kit::theme::{self, icons};
use axcenity_editor_kit::{responsive, widgets};

pub mod agent;
mod drawer;
pub mod install;
mod listen;
mod packs;
#[cfg(test)]
mod search_tests;
mod views;

pub use drawer::size_text;
use install::{DownloadResult, Installed, download};
pub use views::View;

const PAGE: usize = 24;
const RESOLUTIONS: [&str; 4] = ["1K", "2K", "4K", "8K"];
const FORMATS: [&str; 2] = ["JPG", "PNG"];
const PREVIEW_LIMIT: u64 = 2 * 1024 * 1024;
/// How many previews are fetched at once.
const PREVIEW_FETCHERS: usize = 6;
/// A result card's width and height, and its picture's side.
const CARD: egui::Vec2 = egui::vec2(124.0, 178.0);
const CARD_PICTURE: f32 = 112.0;
/// The largest a preview is shown when its card is hovered.
const HOVER_PREVIEW: f32 = 256.0;
/// From this width the details drawer sits beside the results.
const DRAWER_BESIDE_FROM: f32 = 620.0;
/// The Sounds tab's licence notice (Paul's wording, 2026-11-11).
pub const SOUND_LICENCE_NOTICE: &str = "Sound assets obtained through this provider are not \
    licensed for commercial use unless their individual source licenses explicitly permit it. \
    Always review the original asset license before using an asset in a project.";

/// Which sources a search asks.
#[derive(Clone, Copy)]
enum Sources {
    /// Every source that has the tab's kind.
    All,
    One(&'static dyn AssetSource),
}

impl Sources {
    /// The sources to ask for `kind`.
    fn list(self, kind: Kind) -> Vec<&'static dyn AssetSource> {
        match self {
            Sources::All => axcenity_toolbox::sources_for(kind),
            Sources::One(source) => vec![source],
        }
    }

    /// The menu's text: "All sources" or the source's name.
    fn label(self) -> &'static str {
        match self {
            Sources::All => tr("All sources"),
            Sources::One(source) => source.info().name,
        }
    }

    /// Whether this is `other` (two `All`s, or the same source).
    fn is(self, other: Sources) -> bool {
        match (self, other) {
            (Sources::All, Sources::All) => true,
            (Sources::One(a), Sources::One(b)) => a.info().key == b.info().key,
            _ => false,
        }
    }
}

/// Where a texture got for a purpose goes once it's in the project.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Terrain Studio's "From Depot…" for this layer.
    TerrainLayer(InstanceId),
    /// A card was dragged out of the Toolbox and let go over the viewport
    /// (roadmap G1): what it brings is placed there, as a tile dropped from
    /// the Assets panel would be.
    Drop(Spot),
    /// A card was dragged out of the Toolbox and let go over the Assets
    /// panel (roadmap G1): what it brings is got into the project and the
    /// panel shows it, as Get does with nothing placed.
    Assets,
}

/// Where a Toolbox card was let go over the viewport: the point on the
/// surface under the mouse, the way that surface faces, and the part or UI
/// element there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub point: Vector3,
    pub normal: Vector3,
    pub part: Option<InstanceId>,
    pub ui: Option<InstanceId>,
}

/// The drag payload of a Toolbox card (its picture is the handle): the
/// result's key in the page shown and its name. The editor hands it to
/// [`ToolboxPanel::get_dropped`] when it's let go over the viewport or the
/// Assets panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardDrag {
    pub key: String,
    pub name: String,
}

/// What the editor should do after the panel drew.
#[derive(Debug, PartialEq)]
pub enum ToolboxAction {
    /// A sentence for the Console; `error` for a failure.
    Notice { error: bool, text: String },
    /// A texture set is in the project at `path` (its `.texture.json`);
    /// with a target, fill it.
    TextureSet {
        path: String,
        name: String,
        target: Option<Target>,
    },
    /// A sky is in the project: ask whether to use it.
    AskSky(String),
    /// A sound is in the project at `path`; the Assets panel should show
    /// it. With a [`Target::Drop`], place it there.
    Sound {
        path: String,
        target: Option<Target>,
    },
    /// A model is in the asset directory: open the Import dialog on it, and
    /// record the install under `key` once it's imported.
    ImportModel {
        file: PathBuf,
        key: String,
        variant: String,
    },
    /// Write a material file from the texture set at `set` and open it.
    MakeMaterial { set: String, name: String },
    /// Show the Downloaded / Imported Assets tab.
    OpenInventory,
    /// Install a shared `.axcenity-plugin` into the project's plugins (or
    /// the user's Plugins folder when no project is open).
    ImportPlugin(PathBuf),
    /// Play a sound result's preview, the file's `bytes`, on its own (the
    /// listen button); `name` is for errors. Stops any it played before.
    PlaySound { name: String, bytes: Vec<u8> },
    /// Stop the preview [`ToolboxAction::PlaySound`] started.
    StopSound,
    /// Show the model `file` (in the asset directory) in Quick Look, a
    /// live 3D view, without importing it.
    LookAt { file: PathBuf, name: String },
}

#[derive(Clone)]
pub struct Listing {
    name: String,
    category: String,
    maps: Vec<String>,
    preview: Option<String>,
    /// The packages Get can install for its kind, such as "2K JPG": one zip
    /// each from ambientCG, loose maps from Poly Haven, a glTF bundle.
    packages: Vec<Variant>,
    /// The source lists its packages only in the full record (Poly Haven),
    /// so Get looks them up first.
    lookup: bool,
    /// The source's record, kept in the metadata database on download.
    record: AssetRecord,
}

impl Listing {
    /// A search result from one of the Toolbox's sources, or a record from
    /// the library.
    pub fn from_record(record: AssetRecord) -> Self {
        let kept = record.clone();
        // Poly Haven and Openverse list files only in the full record.
        let lookup = record.variants.is_empty() && record.provider != AMBIENTCG.info().key;
        let kind = record.kind;
        Self {
            record: kept,
            lookup,
            category: record.categories.first().cloned().unwrap_or_default(),
            maps: record
                .maps
                .iter()
                .map(|map| map_label(map).to_owned())
                .collect(),
            preview: Some(record.thumbnail_url).filter(|url| url.starts_with("https://")),
            packages: record
                .variants
                .into_iter()
                .filter(|variant| usable(kind, variant))
                .collect(),
            name: record.name,
        }
    }

    fn key(&self) -> String {
        self.record.key()
    }
}

/// What the panel offers for one kind of asset.
struct KindRules {
    /// The tab's label and the plural in messages.
    label: &'static str,
    noun: &'static str,
    /// The format menu, in order of preference when one is missing.
    formats: &'static [&'static str],
    /// Whether the resolution menu applies.
    resolution: bool,
    /// Files taken out of a zip package.
    extract: &'static [&'static str],
    /// Licences searched for (empty: any). Sounds have their own licences;
    /// the default keeps the ones a game can use with at most a credit.
    licenses: &'static [&'static str],
}

const SKY_EXTENSIONS: [&str; 2] = ["hdr", "exr"];
/// What a model package may bring: the model, its buffers and textures.
const MODEL_EXTENSIONS: [&str; 7] = ["gltf", "glb", "bin", "fbx", "png", "jpg", "jpeg"];

fn rules(kind: Kind) -> KindRules {
    match kind {
        Kind::Hdri => KindRules {
            label: tr("Skies"),
            noun: tr("skies"),
            formats: &["HDR", "EXR"],
            resolution: true,
            extract: &SKY_EXTENSIONS,
            licenses: &[],
        },
        Kind::Sound => KindRules {
            label: tr("Sounds"),
            noun: tr("sounds"),
            formats: &["MP3", "OGG", "WAV", "FLAC"],
            resolution: false,
            extract: &AUDIO_EXTENSIONS,
            licenses: &[license::CC0, license::PD, license::CC_BY],
        },
        Kind::Model => KindRules {
            label: tr("Models"),
            noun: tr("models"),
            formats: &["GLTF", "FBX"],
            resolution: true,
            extract: &MODEL_EXTENSIONS,
            licenses: &[],
        },
        Kind::Texture | Kind::Sprites => KindRules {
            label: tr("Textures"),
            noun: tr("materials"),
            formats: &FORMATS,
            resolution: true,
            extract: &TEXTURE_EXTENSIONS,
            licenses: &[],
        },
    }
}

/// The kinds the panel has tabs for, in order.
const KINDS: [Kind; 4] = [Kind::Texture, Kind::Hdri, Kind::Model, Kind::Sound];

/// Whether Get can install a package of a `kind` asset: for textures one
/// zip or loose maps of JPG or PNG images (the formats the engine reads);
/// for skies one HDR or EXR file, or a zip of them; for models a glTF or
/// FBX bundle, or a zip; for sounds one file the engine plays.
fn usable(kind: Kind, variant: &Variant) -> bool {
    let format_known = rules(kind)
        .formats
        .iter()
        .any(|format| variant.format.eq_ignore_ascii_case(format));
    let shape = match variant.package {
        Package::Archive => variant.files.len() == 1 && kind != Kind::Sound,
        Package::Maps => !variant.files.is_empty() && kind == Kind::Texture,
        Package::Single => variant.files.len() == 1 && !matches!(kind, Kind::Texture | Kind::Model),
        Package::Bundle => !variant.files.is_empty() && kind == Kind::Model,
    };
    // ambientCG labels its HDRI and model zips by resolution ("4K",
    // "LQ-2K-JPG"), so what's in them is known only once they're unpacked.
    let unlabelled_zip = variant.package == Package::Archive
        && (kind == Kind::Model || (kind == Kind::Hdri && variant.format.is_empty()));
    shape && (format_known || unlabelled_zip)
}

/// Leaves out loose maps the texture set doesn't need: a DirectX normal
/// map when there's an OpenGL one, and a packed AO/roughness/metalness map
/// when the separate maps are there.
fn needed_maps(variant: &Variant) -> Variant {
    let has = |map: &str| {
        variant
            .files
            .iter()
            .any(|file| file.map.as_deref() == Some(map))
    };
    let mut variant = variant.clone();
    if variant.package == Package::Maps {
        let skip_dx = has("normal");
        let skip_arm = has("ao") && has("roughness");
        variant.files.retain(|file| match file.map.as_deref() {
            Some("normal_dx") => !skip_dx,
            Some("arm") => !skip_arm,
            _ => true,
        });
    }
    variant
}

/// A source's id as a folder name: letters, digits, `_` and `-`.
fn folder_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// How a map's name reads on a card.
fn map_label(map: &str) -> &str {
    match map {
        "base_color" => "color",
        "normal" | "normal_dx" => "normal",
        "ao" => "occlusion",
        "height" => "displacement",
        "metallic" => "metalness",
        other => other,
    }
}

struct Page {
    listings: Vec<Listing>,
    /// The search page last asked of each source (from 1).
    number: u32,
    /// The sources that may have more after it, by key.
    more: Vec<&'static str>,
}

struct SearchResult {
    generation: u64,
    /// The page asked for, from 1.
    number: u32,
    found: Found,
}

/// What one search of one or more sources found.
#[derive(Default)]
struct Found {
    /// Interleaved, a source at a time.
    listings: Vec<Listing>,
    /// The sources that may have another page, by key.
    more: Vec<&'static str>,
    /// "Poly Haven: the connection timed out", for each source that failed
    /// while another answered.
    failed: Vec<String>,
}

struct Job<T> {
    rx: Receiver<Result<T, String>>,
}

/// A fetched preview: the asset's key, and `None` if it couldn't be fetched.
type Preview = (String, Option<egui::ColorImage>);

/// What one result card shows.
struct Card {
    key: String,
    name: String,
    detail: String,
    /// Its licence keeps it out of a commercial game.
    blocked: Option<&'static str>,
    /// What Get would fetch ("Gets 2K JPG."), or `None` with no download.
    plan: Option<String>,
    /// A sound's preview to listen to (empty for other kinds or none).
    listen: String,
}

/// The Toolbox tab.
pub struct ToolboxPanel {
    /// The tab: textures, skies, models or sounds.
    kind: Kind,
    /// Where they come from: every source, or ambientCG, Poly Haven or
    /// Openverse.
    sources: Sources,
    /// The one source whose results are shown (the source chips), when
    /// searching all of them.
    only: Option<&'static str>,
    /// The sources that failed in the last search while others answered.
    partial: Option<String>,
    /// Search results or one of the library's lists.
    view: View,
    query: String,
    resolution: String,
    format: String,
    /// Shows sounds whose licence needs care (NC, ND, SA, unknown).
    restricted: bool,
    page: Option<Page>,
    error: Option<String>,
    status: Option<String>,
    search: Option<Job<SearchResult>>,
    download: Option<Job<DownloadResult>>,
    generation: u64,
    cancel: Arc<AtomicBool>,
    /// By asset key: `None` while fetching.
    previews: HashMap<String, Option<egui::TextureHandle>>,
    /// Assets whose preview couldn't be fetched, shown blank.
    no_preview: HashSet<String>,
    preview_tx: Sender<Preview>,
    preview_rx: Receiver<Preview>,
    /// The card whose details are open.
    drawer: Option<drawer::Drawer>,
    /// Where the next texture got goes (Terrain Studio's From Toolbox…).
    target: Option<Target>,
    /// The project the library views were last read for.
    shown_for: Option<PathBuf>,
    /// The collections' names, for the menus.
    collections: Vec<String>,
    /// Searches the popular assets when next drawn (set when it's opened,
    /// so a tab restored with the layout doesn't reach the network).
    search_on_show: bool,
    /// The pack being reviewed (Packs > Import pack…).
    pack: Option<packs::Review>,
    /// The Gets waiting their turn (a pack's Get all).
    queue: VecDeque<Listing>,
    /// An asset to show in its library view, with its details open, when
    /// next drawn (`show_record`).
    reveal: Option<AssetRecord>,
    /// The view menu's Downloaded / Imported Assets… was picked.
    open_inventory: bool,
    /// The sound result being listened to (`listen.rs`).
    listen: Option<listen::Listen>,
    /// Play and stop actions for the editor, handed back after drawing.
    sound_out: Vec<ToolboxAction>,
    /// The model (its key) being downloaded to look at in 3D: when it's
    /// in the library it opens in Quick Look, not the Import dialog.
    look_after: Option<String>,
}

impl Default for ToolboxPanel {
    fn default() -> Self {
        Self::idle()
    }
}

impl ToolboxPanel {
    /// The panel before its first search.
    fn idle() -> Self {
        let (preview_tx, preview_rx) = mpsc::channel();
        Self {
            kind: Kind::Texture,
            sources: Sources::All,
            only: None,
            partial: None,
            view: View::Search,
            query: String::new(),
            resolution: "2K".to_owned(),
            format: "JPG".to_owned(),
            restricted: false,
            page: None,
            error: None,
            status: None,
            search: None,
            download: None,
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            previews: HashMap::new(),
            no_preview: HashSet::new(),
            preview_tx,
            preview_rx,
            drawer: None,
            target: None,
            shown_for: None,
            collections: Vec::new(),
            search_on_show: false,
            pack: None,
            queue: VecDeque::new(),
            reveal: None,
            open_inventory: false,
            listen: None,
            sound_out: Vec::new(),
            look_after: None,
        }
    }

    /// Switches to textures for `target` (Terrain Studio's From Toolbox…):
    /// the next texture got fills it.
    pub fn aim(&mut self, target: Target) {
        self.target = Some(target);
        if self.kind != Kind::Texture {
            self.set_kind(Kind::Texture);
        }
    }

    /// A card dragged out of the panel ([`CardDrag`]) was let go over the
    /// viewport or the Assets panel: Get it, and hand it back with `target`
    /// so the editor places or shows it there. False (with the reason shown in the panel) when it can't be
    /// got now: another download is running or the card is gone.
    pub fn get_dropped(
        &mut self,
        ctx: &egui::Context,
        project: &Path,
        drag: &CardDrag,
        target: Target,
    ) -> bool {
        if self.download.is_some() {
            self.error = Some(tr_args(
                "Wait for the download to finish before dragging {name} in.",
                &[("name", &drag.name)],
            ));
            return false;
        }
        let Some(listing) = self.listing(&drag.key).cloned() else {
            self.error = Some(tr_args(
                "{name} is no longer in the results.",
                &[("name", &drag.name)],
            ));
            return false;
        };
        self.target = Some(target);
        self.start_listing_download(ctx, project, &listing);
        if self.download.is_none() {
            // It had no download; a drop target mustn't wait for the next Get.
            self.target = None;
            return false;
        }
        true
    }

    /// The tab was opened: show the popular assets if nothing is shown.
    pub fn opened(&mut self) {
        self.search_on_show = true;
    }

    /// Polls any in-flight background downloads or searches even when the
    /// Toolbox tab is not currently visible (e.g. after dragging a card onto
    /// the Scene View and switching tabs).
    pub fn poll_background(&mut self, ctx: &egui::Context) -> Vec<ToolboxAction> {
        if self.search.is_some() || self.download.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut actions = Vec::new();
        self.poll(ctx, &mut actions);
        actions
    }

    /// Stops a running download; the project is left as it was.
    pub fn cancel(&mut self) {
        self.queue.clear();
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Draws the tab. `project` is the open project's folder; `can_edit`
    /// is false during Play, when nothing is installed.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        project: Option<&Path>,
        can_edit: bool,
    ) -> Vec<ToolboxAction> {
        let ctx = ui.ctx().clone();
        if self.search.is_some() || self.download.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let mut actions = Vec::new();
        self.poll(&ctx, &mut actions);
        self.poll_listen();
        if can_edit {
            self.advance_queue(&ctx, project);
        }
        self.load_previews(&ctx);
        if self.search_on_show
            && self.view == View::Search
            && self.page.is_none()
            && self.search.is_none()
        {
            self.start_search(&ctx, 1);
        }
        self.search_on_show = false;
        if self.shown_for.as_deref() != project || self.reveal.is_some() {
            self.shown_for = project.map(Path::to_owned);
            self.refresh_collections();
            if self.view != View::Search {
                self.load_view(&ctx);
            }
        }
        if let Some(record) = self.reveal.take() {
            let key = record.key();
            if self.listing(&key).is_some() {
                self.open_drawer(&ctx, project, &key);
            } else {
                // Not in the library view (its download was just removed).
                self.status = Some(tr_args(
                    "{name} isn't in the library any more. Search for it to get it again.",
                    &[("name", &record.name)],
                ));
            }
        }
        if std::mem::take(&mut self.open_inventory) {
            actions.push(ToolboxAction::OpenInventory);
        }
        let palette = theme::palette(&ctx);
        self.kind_tabs(ui);
        if self.kind == Kind::Sound {
            sound_licence_notice(ui);
        }
        responsive::toolbar(ui, |ui| {
            self.view_choice(ui);
            responsive::room_for(ui, 60.0);
            if let Some(packs::PackAction::ImportPlugin(file)) = self.packs_menu(ui) {
                actions.push(ToolboxAction::ImportPlugin(file));
            }
            if self.view == View::Search {
                responsive::room_for(ui, 120.0);
                self.source_choice(ui);
                let kind = rules(self.kind);
                responsive::room_for(ui, 120.0);
                let width = ui.available_size_before_wrap().x.clamp(80.0, 160.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text(tr_args("Search {noun}", &[("noun", &kind.noun)]))
                        .desired_width(width),
                );
                let enter =
                    response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if (ui
                    .add_enabled(
                        self.search.is_none(),
                        widgets::button(
                            widgets::Role::Secondary,
                            Some(icons::MAGNIFYING_GLASS),
                            tr("Search"),
                            &palette,
                        ),
                    )
                    .clicked()
                    || enter)
                    && self.search.is_none()
                {
                    self.start_search(ui.ctx(), 1);
                }
            }
            let kind = rules(self.kind);
            if kind.resolution {
                responsive::room_for(ui, 70.0);
                self.choice(ui, "toolbox resolution", &RESOLUTIONS, true);
            }
            responsive::room_for(ui, 70.0);
            self.choice(ui, "toolbox format", kind.formats, false);
            if self.kind == Kind::Sound
                && self.view == View::Search
                && ui
                    .checkbox(&mut self.restricted, tr("Show restricted"))
                    .on_hover_text(tr(
                        "Also show sounds whose license is non-commercial, no-derivatives, \
                         share-alike or unknown. Each is marked with why it needs care.",
                    ))
                    .changed()
            {
                self.start_search(ui.ctx(), 1);
            }
        });
        if let Some(Target::TerrainLayer(_)) = self.target {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(tr("The next texture you get fills the terrain layer."))
                        .color(palette.accent_text),
                );
                if ui.small_button(tr("Stop")).clicked() {
                    self.target = None;
                }
            });
        }
        if let Some(error) = &self.error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        if let Some(partial) = &self.partial
            && self.view == View::Search
        {
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!("{} {partial}", icons::WARNING))
                        .color(ui.visuals().warn_fg_color),
                )
                .wrap(),
            );
        }
        if let Some(status) = self.status.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(status);
                if self.download.is_some() && ui.small_button(tr("Cancel")).clicked() {
                    self.cancel();
                }
            });
        }
        self.pack_review(ui, project, can_edit);
        ui.add_space(4.0);
        let credit = self
            .sources
            .list(self.kind)
            .iter()
            .map(|source| source.info().credit)
            .collect::<Vec<_>>()
            .join(" · ");
        let search_view = self.view == View::Search;
        let open = self.drawer.is_some();
        let width = ui.available_width();
        if open && width >= DRAWER_BESIDE_FROM {
            responsive::split(ui, DRAWER_BESIDE_FROM, 0.62, |ui, pane| {
                if pane == 0 {
                    self.results(ui, project, can_edit);
                } else {
                    self.drawer_pane(ui, project, can_edit, &mut actions);
                }
            });
        } else {
            self.results(ui, project, can_edit);
            if open {
                ui.separator();
                self.drawer_pane(ui, project, can_edit, &mut actions);
            }
        }
        // Where the results come from (Poly Haven's API terms ask for it).
        if search_view {
            ui.label(egui::RichText::new(credit).weak().small());
        }
        actions.append(&mut self.sound_out);
        actions
    }

    /// Textures, Skies, Models and Sounds.
    fn kind_tabs(&mut self, ui: &mut egui::Ui) {
        let mut picked = None;
        ui.horizontal_wrapped(|ui| {
            for kind in KINDS {
                if ui
                    .selectable_label(self.kind == kind, rules(kind).label)
                    .clicked()
                    && self.kind != kind
                {
                    picked = Some(kind);
                }
            }
        });
        if let Some(kind) = picked
            && self.search.is_none()
        {
            self.set_kind(kind);
            if self.view == View::Search {
                self.start_search(ui.ctx(), 1);
            } else {
                self.load_view(ui.ctx());
            }
        }
    }

    /// Picks another kind: all its sources (or its only one) and its first
    /// format. Searches when the panel is next drawn.
    fn set_kind(&mut self, kind: Kind) {
        let sources = axcenity_toolbox::sources_for(kind);
        let Some(first) = sources.first() else {
            return;
        };
        if kind != Kind::Sound {
            self.stop_listening();
            self.listen = None;
        }
        self.kind = kind;
        self.sources = if sources.len() > 1 {
            Sources::All
        } else {
            Sources::One(*first)
        };
        self.only = None;
        self.format = rules(kind).formats[0].to_owned();
        self.page = None;
        self.drawer = None;
        self.error = None;
    }

    /// The source menu: All sources (when the kind has more than one), then
    /// each source. Picking another searches it.
    fn source_choice(&mut self, ui: &mut egui::Ui) {
        let mut picked = None;
        let sources = axcenity_toolbox::sources_for(self.kind);
        let mut choices: Vec<Sources> = Vec::new();
        if sources.len() > 1 {
            choices.push(Sources::All);
        }
        choices.extend(sources.into_iter().map(Sources::One));
        egui::ComboBox::from_id_salt("toolbox source")
            .selected_text(self.sources.label())
            .show_ui(ui, |ui| {
                for choice in choices {
                    let current = choice.is(self.sources);
                    if ui.selectable_label(current, choice.label()).clicked() && !current {
                        picked = Some(choice);
                    }
                }
            })
            .response
            .on_hover_text(tr("Search every source at once, or just one."));
        if let Some(sources) = picked
            && self.search.is_none()
        {
            self.sources = sources;
            self.start_search(ui.ctx(), 1);
        }
    }

    /// The source chips above results from every source: each source's
    /// count, and a click shows only its results (again to show all).
    fn source_chips(&mut self, ui: &mut egui::Ui) {
        if !matches!(self.sources, Sources::All) || self.view != View::Search {
            return;
        }
        let Some(page) = &self.page else {
            return;
        };
        let counts: Vec<(&'static str, &'static str, usize)> = self
            .sources
            .list(self.kind)
            .iter()
            .map(|source| {
                let info = source.info();
                let count = page
                    .listings
                    .iter()
                    .filter(|listing| listing.record.provider == info.key)
                    .count();
                (info.key, info.name, count)
            })
            .collect();
        let mut picked = None;
        responsive::toolbar(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if widgets::chip(ui, tr("All"), self.only.is_none()).clicked() {
                picked = Some(None);
            }
            for (key, name, count) in counts {
                let on = self.only == Some(key);
                if widgets::chip(ui, &format!("{name} {count}"), on)
                    .on_hover_text(format!("Show only the results from {name}."))
                    .clicked()
                {
                    picked = Some(if on { None } else { Some(key) });
                }
            }
        });
        if let Some(only) = picked {
            self.only = only;
        }
    }

    fn choice(&mut self, ui: &mut egui::Ui, id: &str, options: &[&str], resolution: bool) {
        let selected = if resolution {
            self.resolution.clone()
        } else {
            self.format.clone()
        };
        egui::ComboBox::from_id_salt(id)
            .selected_text(&selected)
            .width(56.0)
            .show_ui(ui, |ui| {
                for option in options {
                    let value = (*option).to_owned();
                    if resolution {
                        ui.selectable_value(&mut self.resolution, value, *option);
                    } else {
                        ui.selectable_value(&mut self.format, value, *option);
                    }
                }
            });
    }

    fn results(&mut self, ui: &mut egui::Ui, project: Option<&Path>, can_edit: bool) {
        self.source_chips(ui);
        let Some(page) = self.page.as_ref() else {
            if self.search.is_some() {
                ui.label(tr("Searching…"));
            } else if self.view == View::Search && self.error.is_none() {
                let whose = match self.sources {
                    Sources::All => tr("every source").to_owned(),
                    Sources::One(source) => source.info().name.to_owned(),
                };
                ui.weak(tr_args(
                    "Press Search to see the most popular {noun} from {whose}, or type what you're \
                     after.",
                    &[("noun", &rules(self.kind).noun), ("whose", &whose)],
                ));
            }
            return;
        };
        if page.listings.is_empty() {
            ui.label(self.view.empty_text(rules(self.kind).noun));
            return;
        }
        let more = !page.more.is_empty();
        let all_sources = matches!(self.sources, Sources::All) && self.view == View::Search;
        let only = self.only.filter(|_| all_sources);
        let cards: Vec<Card> = page
            .listings
            .iter()
            .filter(|listing| only.is_none_or(|key| listing.record.provider == key))
            .map(|listing| {
                let maps = listing.maps.join(", ");
                let record = &listing.record;
                let detail = if record.kind == Kind::Sound {
                    // Each sound has its own licence and author: show both.
                    let author = record
                        .authors
                        .first()
                        .map_or(tr("unknown author"), String::as_str);
                    format!(
                        "{} · {author}",
                        license::display(&record.license, &record.license_version)
                    )
                } else if maps.is_empty() {
                    listing.category.clone()
                } else if listing.category.is_empty() {
                    maps
                } else {
                    format!("{} · {maps}", listing.category)
                };
                // Results from several sources say whose each one is.
                let detail = if all_sources {
                    let source = provenance::source_name(&record.provider);
                    if detail.is_empty() {
                        source
                    } else {
                        format!("{source} · {detail}")
                    }
                } else {
                    detail
                };
                Card {
                    key: listing.key(),
                    name: listing.name.clone(),
                    detail,
                    blocked: license::commercial_block(&record.license),
                    listen: if record.kind == Kind::Sound {
                        record.preview_url.clone()
                    } else {
                        String::new()
                    },
                    plan: self
                        .package(listing)
                        .map(|choice| choice.describe())
                        .or_else(|| {
                            listing.lookup.then(|| {
                                tr_args(
                                    "Gets the nearest to {resolution} {format}.",
                                    &[("resolution", &self.resolution), ("format", &self.format)],
                                )
                            })
                        }),
                }
            })
            .collect();
        let height = (ui.available_height() - 24.0).max(120.0);
        let can_get = can_edit && project.is_some();
        egui::ScrollArea::vertical()
            .id_salt("toolbox results")
            .max_height(height)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                    for card in &cards {
                        ui.allocate_ui_with_layout(
                            CARD,
                            egui::Layout::top_down(egui::Align::Center),
                            |ui| {
                                ui.set_min_size(CARD);
                                self.card(ui, project, can_get, card);
                            },
                        );
                    }
                });
            });
        if self.view == View::Search
            && more
            && ui
                .add_enabled(self.search.is_none(), egui::Button::new(tr("More")))
                .clicked()
        {
            let next = self.page.as_ref().map_or(1, |page| page.number + 1);
            self.start_search(ui.ctx(), next);
        }
    }

    /// One result: its preview (larger when hovered; click for details),
    /// name, kind and Get.
    fn card(&mut self, ui: &mut egui::Ui, project: Option<&Path>, can_get: bool, card: &Card) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let gettable = can_get && card.plan.is_some() && self.download.is_none();
        // The picture can be dragged onto the viewport when Get would work.
        let sense = if gettable {
            egui::Sense::click_and_drag()
        } else {
            egui::Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(CARD_PICTURE), sense);
        if gettable && response.drag_started() {
            egui::DragAndDrop::set_payload(
                ui.ctx(),
                CardDrag {
                    key: card.key.clone(),
                    name: card.name.clone(),
                },
            );
        }
        if gettable && response.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(pos) = ui.ctx().pointer_interact_pos() {
                egui::Area::new(egui::Id::new("toolbox_drag_ghost"))
                    .order(egui::Order::Tooltip)
                    .interactable(false)
                    .fixed_pos(pos + egui::vec2(12.0, 12.0))
                    .show(ui.ctx(), |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.label(format!("{} {}", icons::CLOUD_ARROW_DOWN, card.name));
                        });
                    });
            }
        }
        let preview = self.previews.get(&card.key);
        let selected = self
            .drawer
            .as_ref()
            .is_some_and(|drawer| drawer.key == card.key);
        ui.painter()
            .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
        match preview {
            Some(Some(texture)) => {
                egui::Image::new(texture)
                    .corner_radius(4.0)
                    .paint_at(ui, rect);
            }
            Some(None) => {
                egui::Spinner::new().paint_at(ui, rect.shrink(CARD_PICTURE / 3.0));
            }
            None => {}
        }
        if selected {
            ui.painter().rect_stroke(
                rect,
                4.0,
                egui::Stroke::new(2.0_f32, ui.visuals().selection.stroke.color),
                egui::StrokeKind::Inside,
            );
        }
        let mut tip = format!("{}\n{}", card.name, card.detail);
        if let Some(why) = card.blocked {
            tip.push_str(&tr_args(
                "\nNot for a commercial game: {why}.",
                &[("why", &why)],
            ));
        }
        tip.push_str(if gettable {
            tr("\nClick for details, or drag it onto the scene or the Assets panel.")
        } else {
            tr("\nClick for details.")
        });
        let clicked = response.clicked();
        match preview {
            Some(Some(texture)) => {
                let texture = texture.clone();
                response.on_hover_ui(|ui| {
                    ui.add(egui::Image::new(&texture).max_size(egui::Vec2::splat(HOVER_PREVIEW)));
                    ui.label(&tip);
                });
            }
            _ => {
                response.on_hover_text(&tip);
            }
        }
        if clicked {
            self.open_drawer(ui.ctx(), project, &card.key);
        }
        ui.add(egui::Label::new(&card.name).truncate());
        let detail = match card.blocked {
            Some(_) => egui::RichText::new(format!("{} {}", icons::WARNING, card.detail))
                .color(ui.visuals().warn_fg_color)
                .small(),
            None => egui::RichText::new(&card.detail).weak().small(),
        };
        ui.add(egui::Label::new(detail).truncate());
        let sound = self.kind == Kind::Sound;
        ui.horizontal(|ui| {
            let button = ui.add_enabled(gettable, egui::Button::new(tr("Get")));
            let button = match &card.plan {
                Some(plan) if can_get => button.on_hover_text(plan),
                Some(_) => button
                    .on_disabled_hover_text(tr("Open a project (and stop Play) to get assets.")),
                None => button.on_disabled_hover_text(tr_args(
                    "{name} has no download.",
                    &[("name", &card.name)],
                )),
            };
            if button.clicked()
                && let Some(project) = project
            {
                self.start_download(ui.ctx(), project, &card.key);
            }
            if sound && listen::button(ui, &self.listen, &card.key, &card.name, &card.listen) {
                self.listen_clicked(ui.ctx(), &card.key, &card.name, &card.listen);
            }
        });
    }

    /// The listing with this key, in the page shown.
    fn listing(&self, key: &str) -> Option<&Listing> {
        self.page
            .as_ref()?
            .listings
            .iter()
            .find(|listing| listing.key() == key)
    }

    /// The package Get fetches for `listing`: the chosen resolution and
    /// format, else the nearest there is (`variants::choose`).
    fn package<'a>(&self, listing: &'a Listing) -> Option<Choice<'a>> {
        pick(listing, &self.resolution, &self.format)
    }

    /// Searches page `number` (from 1): the first page anew, a later one
    /// (More) from the sources that said they have more.
    fn start_search(&mut self, ctx: &egui::Context, number: u32) {
        let mut sources = self.sources.list(self.kind);
        if number <= 1 {
            self.generation += 1;
            self.page = None;
            self.only = None;
        } else if let Some(page) = &self.page {
            sources.retain(|source| page.more.contains(&source.info().key));
        }
        self.view = View::Search;
        self.error = None;
        self.partial = None;
        self.status = Some(tr("Searching…").to_owned());
        let generation = self.generation;
        let query = self.query.trim().to_owned();
        let kind = self.kind;
        let restricted = self.restricted;
        let number = number.max(1);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let client = http::Client::new(Duration::from_secs(30));
            let result = search(&client, &sources, kind, &query, number, restricted).map(|found| {
                SearchResult {
                    generation,
                    number,
                    found,
                }
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.search = Some(Job { rx });
    }

    fn start_download(&mut self, ctx: &egui::Context, project: &Path, key: &str) {
        if let Some(listing) = self.listing(key).cloned() {
            self.start_listing_download(ctx, project, &listing);
        }
    }

    fn start_listing_download(&mut self, ctx: &egui::Context, project: &Path, listing: &Listing) {
        // Known now, or (Poly Haven) once the full record is looked up.
        let known = self
            .package(listing)
            .map(|choice| (choice.variant.clone(), choice.notes.join(" ")));
        if known.is_none() && !listing.lookup {
            self.error = Some(tr_args(
                "{name} has no download.",
                &[("name", &listing.name)],
            ));
            return;
        }
        let name = listing.name.clone();
        let record = listing.record.clone();
        let project = project.to_owned();
        let Some(source) = axcenity_toolbox::source(&record.provider) else {
            self.error = Some(tr_args(
                "{name} can't be downloaded from here.",
                &[("name", &name)],
            ));
            return;
        };
        let (resolution, format) = (self.resolution.clone(), self.format.clone());
        self.error = None;
        self.status = Some(match &known {
            Some((variant, notes)) => tr_args(
                "Downloading {name} ({variant})… {notes}",
                &[
                    ("name", &name),
                    ("variant", &variant.label),
                    ("notes", &notes),
                ],
            )
            .trim_end()
            .to_owned(),
            None => tr_args("Downloading {name}…", &[("name", &name)]),
        });
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel);
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let client = http::Client::new(Duration::from_secs(15 * 60));
            let mut notes = String::new();
            let outcome = (|| {
                let (record, variant) = match known {
                    Some((variant, known_notes)) => {
                        notes = known_notes;
                        (record, variant)
                    }
                    None => {
                        let full = source
                            .record(&client, &record.id)
                            .map_err(|err| err.to_string())?;
                        let listing = Listing::from_record(full.clone());
                        let choice = pick(&listing, &resolution, &format).ok_or_else(|| {
                            tr_args(
                                "it has no {noun} the engine reads",
                                &[("noun", &rules(full.kind).noun)],
                            )
                        })?;
                        notes = choice.notes.join(" ");
                        let variant = choice.variant.clone();
                        (full, variant)
                    }
                };
                let assets = directory::locate().ok_or_else(|| {
                    format!(
                        "there is no asset directory; set {} to a folder",
                        directory::ENV
                    )
                })?;
                let variant = needed_maps(&variant);
                download(
                    &client, source, &assets, &project, &record, &variant, &cancel,
                )
            })();
            let result = match outcome {
                Ok(DownloadResult::Saved { text, installed }) if !notes.is_empty() => {
                    Ok(DownloadResult::Saved {
                        text: format!("{text} {notes}"),
                        installed,
                    })
                }
                Ok(other) => Ok(other),
                Err(err) => Err(tr_args(
                    "Could not get {name}: {err}",
                    &[("name", &name), ("err", &err)],
                )),
            };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        self.download = Some(Job { rx });
    }

    /// Finished searches, look-ups and downloads since last frame.
    fn poll(&mut self, ctx: &egui::Context, actions: &mut Vec<ToolboxAction>) {
        let search = self.search.take();
        if let Some(job) = search {
            match job.rx.try_recv() {
                Ok(Ok(result)) => self.accept_search(ctx, result),
                Ok(Err(err)) => {
                    self.status = None;
                    self.error = Some(tr_args("Could not search: {err}", &[("err", &err)]));
                }
                Err(TryRecvError::Empty) => self.search = Some(job),
                Err(TryRecvError::Disconnected) => {
                    self.status = None;
                    self.error = Some(tr("Could not search.").to_owned());
                }
            }
        }
        self.poll_drawer();
        let Some(job) = self.download.take() else {
            return;
        };
        match job.rx.try_recv() {
            Ok(Ok(DownloadResult::Saved { text, installed })) => {
                self.status = None;
                match installed {
                    // Got to look at, not to import (Look in 3D).
                    Installed::Model { file, key, .. }
                        if self.look_after.as_deref() == Some(key.as_str()) =>
                    {
                        self.look_after = None;
                        let name = self
                            .listing(&key)
                            .map_or_else(|| key.clone(), |listing| listing.name.clone());
                        actions.push(ToolboxAction::Notice {
                            error: false,
                            text: tr_args(
                                "{name} is in your library now: Get imports it without downloading it again.",
                                &[("name", &name)],
                            ),
                        });
                        actions.push(ToolboxAction::LookAt { file, name });
                    }
                    installed => {
                        actions.push(ToolboxAction::Notice { error: false, text });
                        actions.push(installed_action(installed, &mut self.target));
                    }
                }
                self.refresh_drawer();
                if self.view != View::Search {
                    self.load_view(ctx);
                }
            }
            Ok(Ok(DownloadResult::Cancelled)) => {
                self.status = None;
                self.look_after = None;
            }
            Ok(Err(err)) => {
                self.status = None;
                self.look_after = None;
                self.error = Some(err.clone());
                actions.push(ToolboxAction::Notice {
                    error: true,
                    text: err,
                });
            }
            Err(TryRecvError::Empty) => {
                self.download = Some(job);
            }
            Err(TryRecvError::Disconnected) => {
                self.status = None;
                let err = tr("Could not download that asset.").to_owned();
                self.error = Some(err.clone());
                actions.push(ToolboxAction::Notice {
                    error: true,
                    text: err,
                });
            }
        }
    }

    fn accept_search(&mut self, ctx: &egui::Context, result: SearchResult) {
        if result.generation != self.generation {
            return;
        }
        self.status = None;
        let Found {
            listings,
            more,
            failed,
        } = result.found;
        if !failed.is_empty() {
            self.partial = Some(tr_args(
                "Showing the other sources' results. Could not search {failed}.",
                &[("failed", &(failed.join("; ")))],
            ));
        }
        let page = self.page.get_or_insert_with(|| Page {
            listings: Vec::new(),
            number: 0,
            more: Vec::new(),
        });
        let fresh = merge(&mut page.listings, listings);
        page.number = result.number;
        page.more = more;
        self.fetch_previews_for(ctx, &fresh);
    }

    /// Starts fetching the previews of `listings` not seen before.
    fn fetch_previews_for(&mut self, ctx: &egui::Context, listings: &[Listing]) {
        let wanted: VecDeque<(String, String)> = listings
            .iter()
            .filter(|listing| {
                let key = listing.key();
                !self.previews.contains_key(&key) && !self.no_preview.contains(&key)
            })
            .filter_map(|listing| Some((listing.key(), listing.preview.clone()?)))
            .collect();
        for (key, _) in &wanted {
            self.previews.insert(key.clone(), None);
        }
        fetch_previews(ctx, wanted, &self.preview_tx);
    }

    fn load_previews(&mut self, ctx: &egui::Context) {
        for (key, image) in self.preview_rx.try_iter() {
            match image {
                Some(image) => {
                    let handle = ctx.load_texture(
                        format!("toolbox {key}"),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.previews.insert(key, Some(handle));
                }
                None => {
                    self.previews.remove(&key);
                    self.no_preview.insert(key);
                }
            }
        }
    }
}

/// The asset directory and its database, opened for a moment.
fn library() -> Result<(AssetDirectory, Database), String> {
    let root = directory::locate().ok_or_else(|| {
        format!(
            "there is no asset directory; set {} to a folder",
            directory::ENV
        )
    })?;
    let dir = AssetDirectory::open(&root).map_err(|err| err.to_string())?;
    let db = Database::open(&dir.database_path()).map_err(|err| err.to_string())?;
    Ok((dir, db))
}

/// The package Get fetches for `listing` at a resolution and format such as
/// "2K" and "JPG": that one, else the nearest there is (`variants::choose`).
fn pick<'a>(listing: &'a Listing, resolution: &str, format: &str) -> Option<Choice<'a>> {
    let resolution = resolution.to_ascii_lowercase();
    let format = format.to_ascii_lowercase();
    let fallbacks: Vec<String> = rules(listing.record.kind)
        .formats
        .iter()
        .map(|format| format.to_ascii_lowercase())
        .collect();
    let fallbacks: Vec<&str> = fallbacks.iter().map(String::as_str).collect();
    variants::choose(&listing.packages, &resolution, &format, &fallbacks)
}

/// Page `number` of `kind` assets matching `query` from each of `sources`
/// at once (most popular first; sounds only with the licences `rules`
/// keeps unless `restricted`), interleaved a source at a time. A source
/// that fails is named in [`Found::failed`] while another answered; when
/// every one fails, the search fails with each one's reason.
fn search(
    http: &dyn Http,
    sources: &[&dyn AssetSource],
    kind: Kind,
    query: &str,
    number: u32,
    restricted: bool,
) -> Result<Found, String> {
    let mut wanted = Query::new(query, kind);
    if !restricted {
        wanted.licenses = rules(kind)
            .licenses
            .iter()
            .map(|code| (*code).to_owned())
            .collect();
    }
    wanted.per_page = PAGE as u32;
    wanted.page = number.max(1);
    // Each source on its own thread, so a slow one doesn't hold up the rest.
    let answers: Vec<(&dyn AssetSource, Result<SearchPage, SourceError>)> =
        std::thread::scope(|scope| {
            let asks: Vec<_> = sources
                .iter()
                .map(|&source| {
                    let wanted = &wanted;
                    (source, scope.spawn(move || source.search(http, wanted)))
                })
                .collect();
            asks.into_iter()
                .map(|(source, ask)| {
                    let answer = ask
                        .join()
                        .unwrap_or(Err(SourceError::Refused("the search stopped unexpectedly")));
                    (source, answer)
                })
                .collect()
        });
    let mut found = Found::default();
    let mut errors = Vec::new();
    let mut lists = Vec::new();
    for (source, answer) in answers {
        let info = source.info();
        match answer {
            Ok(page) => {
                let shown = u64::from(wanted.page - 1) * u64::from(wanted.per_page)
                    + page.records.len() as u64;
                if page.more || page.total.is_some_and(|total| total > shown) {
                    found.more.push(info.key);
                }
                lists.push(page.records);
            }
            Err(err) => errors.push(format!("{}: {err}", info.name)),
        }
    }
    if lists.is_empty() && !errors.is_empty() {
        return Err(errors.join("; "));
    }
    found.failed = errors;
    found.listings = interleave(lists)
        .into_iter()
        .map(Listing::from_record)
        .collect();
    Ok(found)
}

/// One list from several, taking the next of each in turn: the first of
/// each, then the second of each, and so on.
fn interleave<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    let mut iters: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::new();
    loop {
        let before = out.len();
        for iter in &mut iters {
            out.extend(iter.next());
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Adds `more` to `shown`, leaving out any asset already there (or twice
/// in `more`); returns the ones added. Assets are the same when their
/// source and id are: two sources' assets are never merged, since their
/// files and licences differ.
fn merge(shown: &mut Vec<Listing>, more: Vec<Listing>) -> Vec<Listing> {
    let mut seen: HashSet<String> = shown.iter().map(Listing::key).collect();
    let fresh: Vec<Listing> = more
        .into_iter()
        .filter(|listing| seen.insert(listing.key()))
        .collect();
    shown.extend(fresh.iter().cloned());
    fresh
}

/// The Sounds tab's licence notice: a warning box above the results,
/// which every sound card's own licence badge then refines. Its caret
/// folds it to one line (remembered across restarts) so it doesn't take
/// a narrow column's room; folded, it still says what matters.
fn sound_licence_notice(ui: &mut egui::Ui) {
    let palette = theme::palette(ui.ctx());
    let id = egui::Id::new("toolbox sound licence notice folded");
    let folded = ui
        .ctx()
        .data_mut(|data| data.get_persisted::<bool>(id))
        .unwrap_or(false);
    let mut toggle = false;
    egui::Frame::new()
        .fill(palette.surface)
        .stroke(egui::Stroke::new(1.0_f32, palette.warning))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new(icons::WARNING).color(palette.warning));
                let (caret, tip) = if folded {
                    (icons::CARET_DOWN, tr("Show the whole notice"))
                } else {
                    (icons::CARET_UP, tr("Fold the notice to one line"))
                };
                let text = if folded {
                    tr("Not for commercial use unless a sound's own license allows it.")
                } else {
                    SOUND_LICENCE_NOTICE
                };
                let room = ui.available_width() - ui.spacing().interact_size.y - 4.0;
                let label = egui::Label::new(
                    egui::RichText::new(text)
                        .size(theme::type_scale::SMALL)
                        .color(palette.text_secondary),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(room.max(0.0), 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.add(if folded {
                            label.truncate()
                        } else {
                            label.wrap()
                        });
                    },
                );
                if widgets::icon_button(ui, caret, tip, false).clicked() {
                    toggle = true;
                }
            });
        });
    if toggle {
        ui.ctx().data_mut(|data| data.insert_persisted(id, !folded));
    }
    ui.add_space(2.0);
}

/// Fetches each `(id, url)` in `wanted` on a few threads that share one
/// connection pool, sending each preview to `tx` as soon as it's ready.
/// They stop early once the dialog (the receiver) is gone.
fn fetch_previews(ctx: &egui::Context, wanted: VecDeque<(String, String)>, tx: &Sender<Preview>) {
    if wanted.is_empty() {
        return;
    }
    let client = http::Client::new(Duration::from_secs(20));
    let fetchers = PREVIEW_FETCHERS.min(wanted.len());
    let queue = Arc::new(Mutex::new(wanted));
    for _ in 0..fetchers {
        let queue = Arc::clone(&queue);
        let client = client.clone();
        let tx = tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            loop {
                let next = queue.lock().ok().and_then(|mut queue| queue.pop_front());
                let Some((id, url)) = next else {
                    return;
                };
                let image = preview_image(&client, &url);
                if tx.send((id, image)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
    }
}

fn preview_image(client: &http::Client, url: &str) -> Option<egui::ColorImage> {
    let bytes = http::get_bytes(client, url, PREVIEW_LIMIT).ok()?;
    let image = image::load_from_memory(&bytes).ok()?.to_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [image.width() as usize, image.height() as usize],
        image.as_raw(),
    ))
}

/// What the editor does with an asset Get has just installed. A texture set
/// takes any target (a terrain layer or a drop); a sound takes only a drop;
/// a drop on anything else (a sky, a model through the Import dialog) is
/// used up, so it can't place the next Get.
fn installed_action(installed: Installed, target: &mut Option<Target>) -> ToolboxAction {
    // A drag's target is used up by what it got, so the next Get isn't
    // placed or shown where this one was let go.
    let drop = matches!(target, Some(Target::Drop(_) | Target::Assets));
    match installed {
        Installed::TextureSet { path, name } => ToolboxAction::TextureSet {
            path,
            name,
            target: target.take(),
        },
        Installed::Sound(path) => ToolboxAction::Sound {
            path,
            target: if drop { target.take() } else { None },
        },
        Installed::Sky(path) => {
            if drop {
                *target = None;
            }
            ToolboxAction::AskSky(path)
        }
        Installed::Model { file, key, variant } => {
            if drop {
                *target = None;
            }
            ToolboxAction::ImportModel { file, key, variant }
        }
    }
}

#[cfg(test)]
mod tests;
