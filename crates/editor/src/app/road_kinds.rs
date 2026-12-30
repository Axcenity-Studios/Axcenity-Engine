//! Your own road kinds (`docs/architecture/splines.md`, Your own road
//! kinds): a name, a picture and every option of the Roads panel, saved
//! from any kind or from a road in the scene. They sit under "My kinds"
//! beside the built-in ones and draw the same way.
//!
//! A kind is a file (`<id>.roadkind.json`) in the editor's data folder
//! (Road Kinds, beside Templates), so every project has it. A road drawn
//! with one keeps all of its settings itself, as any road does, plus a
//! `RoadKind` attribute naming the kind; the kind is copied into the
//! project too (`assets/roads/kinds/`), so a project sent to someone else
//! still lists it. Changing or deleting a kind never changes a road:
//! "Update roads" after a change does, as one undo step.
//!
//! Each kind is made from one of the built-in kinds (its `base`), which
//! decides what the panel offers for it (lanes and curbs for a road cars
//! drive on, railings for boards), how steep it may climb, and what a road
//! gets for a setting the kind doesn't hold (one added to the engine after
//! the kind was saved).

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use axcenity_core::{Color3, EnumItem};
use axcenity_editor_kit::lengths;
use axcenity_procedural::PathPreset;
use axcenity_procedural::lane_lines;
use eframe::egui::{self, Color32, Rect, vec2};
use serde::{Deserialize, Serialize};

use axcenity_locale::{tr, tr_args};

use super::road_panel::RoadOptions;
use super::*;
use crate::widgets::Tip;

/// The end of a kind's file name.
pub(crate) const KIND_FILE: &str = ".roadkind.json";
/// Where a project keeps copies of the kinds its roads were drawn with.
pub(crate) const PROJECT_FOLDER: &str = "assets/roads/kinds";
/// The attribute naming the kind a road was drawn with (its id).
pub(crate) const ATTRIBUTE: &str = "RoadKind";
/// The format a kind's file is written in.
const VERSION: u32 = 1;
/// The longest side of a kind's picture file, in pixels: four times its
/// card's picture, so it stays sharp on a high-density screen.
const PICTURE_SIDE: u32 = 336;

/// One of a kind's settings: a TerrainPath property's value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Setting {
    Number(f64),
    Bool(bool),
    Text(String),
    Item { enum_name: String, item: String },
    Color([f32; 3]),
}

impl Setting {
    fn of(value: &Value) -> Option<Setting> {
        Some(match value {
            Value::Number(n) => Setting::Number(*n),
            Value::Bool(b) => Setting::Bool(*b),
            Value::String(s) => Setting::Text(s.clone()),
            Value::EnumItem(item) => Setting::Item {
                enum_name: item.enum_name.clone(),
                item: item.item.clone(),
            },
            Value::Color3(c) => Setting::Color([c.r, c.g, c.b]),
            _ => return None,
        })
    }

    fn value(&self) -> Value {
        match self {
            Setting::Number(n) => Value::Number(*n),
            Setting::Bool(b) => Value::Bool(*b),
            Setting::Text(s) => Value::String(s.clone()),
            Setting::Item { enum_name, item } => Value::EnumItem(EnumItem {
                enum_name: enum_name.clone(),
                item: item.clone(),
            }),
            Setting::Color([r, g, b]) => Value::Color3(Color3::new(*r, *g, *b)),
        }
    }
}

/// What a kind's card shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum KindIcon {
    /// A block of ground with the road across it, drawn from its own
    /// options like the built-in kinds' cards.
    #[default]
    Drawn,
    /// One of the editor's icons (its name, as `TREE`), on a colour.
    Symbol { icon: String, color: [u8; 3] },
    /// A picture: the file's name, beside the kind's own file.
    Picture { file: String },
}

/// The colours a kind's icon can sit on.
pub(crate) const ICON_COLORS: [[u8; 3]; 8] = [
    [52, 58, 64],
    [70, 110, 200],
    [46, 140, 90],
    [200, 150, 40],
    [200, 90, 50],
    [180, 60, 80],
    [130, 80, 180],
    [110, 110, 110],
];

/// The editor's icons offered first for a kind, the rest a search away.
pub(crate) const SUGGESTED_ICONS: [&str; 40] = [
    "ROAD_HORIZON",
    "PATH",
    "CAR",
    "TRUCK",
    "BUS",
    "TAXI",
    "JEEP",
    "MOTORCYCLE",
    "BICYCLE",
    "PERSON_SIMPLE_WALK",
    "WHEELCHAIR",
    "FOOTPRINTS",
    "TRAIN",
    "TRAM",
    "TRAFFIC_SIGNAL",
    "TRAFFIC_SIGN",
    "TRAFFIC_CONE",
    "SIGNPOST",
    "BRIDGE",
    "CITY",
    "BUILDINGS",
    "HOUSE",
    "STOREFRONT",
    "FACTORY",
    "BARN",
    "PARK",
    "TREE",
    "TREE_EVERGREEN",
    "TREE_PALM",
    "LEAF",
    "FLOWER",
    "MOUNTAINS",
    "WAVES",
    "SNOWFLAKE",
    "SUN",
    "LIGHTBULB",
    "STAR",
    "HEART",
    "FLAG",
    "MAP_PIN",
];

/// The glyph of the editor's icon called `name` (as `TREE`).
pub(crate) fn icon_glyph(name: &str) -> Option<&'static str> {
    crate::theme::icons::ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, glyph)| *glyph)
}

/// `name` as people read it: `TREE_EVERGREEN` is "Tree evergreen".
fn icon_label(name: &str) -> String {
    let lower = name.replace('_', " ").to_lowercase();
    let mut chars = lower.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => lower,
    }
}

/// One of the user's own kinds of road.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct RoadKind {
    #[serde(default)]
    pub version: u32,
    /// Never changes, even when it's renamed: roads name their kind by it.
    pub id: String,
    pub name: String,
    /// The built-in kind it was made from (as `Street`).
    pub base: String,
    #[serde(default)]
    pub icon: KindIcon,
    /// Its TerrainPath settings, by property name.
    pub settings: BTreeMap<String, Setting>,
}

/// The key a built-in kind is saved under in a kind's file.
fn preset_key(preset: PathPreset) -> String {
    format!("{preset:?}")
}

/// The built-in kind saved under `key`.
fn preset_of_key(key: &str) -> Option<PathPreset> {
    PathPreset::ALL
        .into_iter()
        .find(|preset| preset_key(*preset) == key)
}

impl RoadKind {
    /// A kind called `name` drawn with `options`.
    pub fn new(name: &str, options: &RoadOptions, icon: KindIcon) -> RoadKind {
        let mut kind = RoadKind {
            version: VERSION,
            id: new_id(name),
            name: name.trim().to_owned(),
            base: preset_key(options.kind),
            icon,
            settings: BTreeMap::new(),
        };
        kind.set_options(options);
        kind
    }

    /// Its settings become `options`' (its base kind becomes theirs).
    pub fn set_options(&mut self, options: &RoadOptions) {
        self.base = preset_key(options.kind);
        self.settings = options
            .properties()
            .into_iter()
            .filter_map(|(name, value)| Some((name.to_owned(), Setting::of(&value)?)))
            .collect();
    }

    /// The built-in kind it was made from (a Road, when its file names
    /// one this editor doesn't have).
    pub fn base(&self) -> PathPreset {
        preset_of_key(&self.base).unwrap_or(PathPreset::Road)
    }

    /// Its setting `name`: its own, or else its base kind's.
    pub fn value(&self, name: &str) -> Option<Value> {
        match self.settings.get(name) {
            Some(setting) => Some(setting.value()),
            None => self
                .base()
                .properties()
                .into_iter()
                .find(|(n, _)| *n == name)
                .map(|(_, value)| value),
        }
    }

    /// The Roads panel's options for it.
    pub fn options(&self) -> RoadOptions {
        RoadOptions::from_values(self.base(), |name| self.value(name))
    }

    /// The settings a road drawn as it gets, over its base kind's.
    pub fn properties(&self) -> Vec<(String, Value)> {
        self.settings
            .iter()
            .map(|(name, setting)| (name.clone(), setting.value()))
            .collect()
    }

    /// Its file's name.
    pub fn file_name(&self) -> String {
        format!("{}{KIND_FILE}", self.id)
    }
}

/// A new kind's id: its name in lower case letters and digits, and a
/// few more to tell it from another of the same name.
fn new_id(name: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let slug: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .join("-");
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or_default();
    let mixed = (nanos
        ^ COUNT
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_mul(0x9e37_79b9_7f4a_7c15))
    .wrapping_mul(0x2545_f491_4f6c_dd1d);
    let slug = if slug.is_empty() {
        "road".to_owned()
    } else {
        slug
    };
    format!("{slug}-{:06x}", mixed >> 40)
}

/// Reads every kind in `folder`, by name.
pub(crate) fn read_kinds(folder: &Path) -> Vec<RoadKind> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut kinds: Vec<RoadKind> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(KIND_FILE))
        .filter_map(|entry| read_kind(&entry.path()).ok())
        .collect();
    kinds.sort_by_key(|kind| kind.name.to_lowercase());
    kinds
}

/// Reads the kind in `file`.
pub(crate) fn read_kind(file: &Path) -> Result<RoadKind, String> {
    let text = fs::read_to_string(file).map_err(|error| error.to_string())?;
    let kind: RoadKind = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if kind.id.trim().is_empty() || kind.id.contains(['/', '\\', '.']) {
        return Err("it has no id".to_owned());
    }
    Ok(kind)
}

/// Writes `kind` into `folder`, with its picture (from `from`, the folder
/// it's in now, when that's another).
pub(crate) fn write_kind(
    folder: &Path,
    kind: &RoadKind,
    from: Option<&Path>,
) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    if let (KindIcon::Picture { file }, Some(from)) = (&kind.icon, from)
        && from != folder
    {
        let _ = fs::copy(from.join(file), folder.join(file));
    }
    let text = serde_json::to_string_pretty(kind).map_err(|error| error.to_string())?;
    fs::write(folder.join(kind.file_name()), text + "\n").map_err(|error| error.to_string())
}

/// Takes `kind`'s file and picture out of `folder`.
fn remove_kind(folder: &Path, kind: &RoadKind) {
    let _ = fs::remove_file(folder.join(kind.file_name()));
    if let KindIcon::Picture { file } = &kind.icon {
        let _ = fs::remove_file(folder.join(file));
    }
}

/// Writes the picture in `source` (any PNG, JPEG, BMP or TGA) into
/// `folder` as `<id>.png`, made small enough for a card. Returns its file
/// name there.
pub(crate) fn write_picture(folder: &Path, id: &str, source: &Path) -> Result<String, String> {
    let picture = image::open(source).map_err(|error| error.to_string())?;
    let picture = picture.thumbnail(PICTURE_SIDE, PICTURE_SIDE);
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = format!("{id}.png");
    picture
        .to_rgba8()
        .save_with_format(folder.join(&file), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(file)
}

/// The user's kinds and the open project's, and their pictures.
#[derive(Default)]
pub(crate) struct RoadKinds {
    /// The user's own folder of kinds, which every project lists.
    pub folder: Option<PathBuf>,
    /// The user's kinds, by name.
    pub mine: Vec<RoadKind>,
    /// The open project's kinds that aren't the user's (drawn on another
    /// computer), by name.
    pub project: Vec<RoadKind>,
    /// The project they were read for, and whether they've been read.
    read_for: Option<Option<PathBuf>>,
    /// Pictures read from files, by file, with its time.
    pictures: HashMap<PathBuf, (Option<SystemTime>, Option<egui::TextureHandle>)>,
}

impl RoadKinds {
    /// Every kind, the user's first.
    pub fn all(&self) -> impl Iterator<Item = &RoadKind> {
        self.mine.iter().chain(&self.project)
    }

    /// The kind with `id`.
    pub fn get(&self, id: &str) -> Option<&RoadKind> {
        self.all().find(|kind| kind.id == id)
    }

    /// Whether the kind with `id` is the user's (not only the project's).
    pub fn is_mine(&self, id: &str) -> bool {
        self.mine.iter().any(|kind| kind.id == id)
    }

    /// Reads the kinds again, for the project in `project` (its folder).
    pub fn read(&mut self, project: Option<&Path>) {
        self.mine = self.folder.as_deref().map(read_kinds).unwrap_or_default();
        let theirs = project
            .map(|folder| read_kinds(&folder.join(PROJECT_FOLDER)))
            .unwrap_or_default();
        self.project = theirs
            .into_iter()
            .filter(|kind| !self.mine.iter().any(|mine| mine.id == kind.id))
            .collect();
        self.read_for = Some(project.map(Path::to_path_buf));
    }

    /// Reads them unless they were read for `project` already.
    pub fn read_if_needed(&mut self, project: Option<&Path>) {
        if self.read_for.as_ref().map(|p| p.as_deref()) != Some(project) {
            self.read(project);
        }
    }

    /// The folder `kind`'s files are in.
    fn folder_of(&self, kind: &RoadKind, project: Option<&Path>) -> Option<PathBuf> {
        if self.is_mine(&kind.id) {
            self.folder.clone()
        } else {
            project.map(|folder| folder.join(PROJECT_FOLDER))
        }
    }

    /// `kind`'s picture, read the first time it's asked for and again
    /// when its file changes.
    fn picture(
        &mut self,
        ctx: &egui::Context,
        kind: &RoadKind,
        project: Option<&Path>,
    ) -> Option<egui::TextureHandle> {
        let KindIcon::Picture { file } = &kind.icon else {
            return None;
        };
        let path = self.folder_of(kind, project)?.join(file);
        let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some((when, texture)) = self.pictures.get(&path)
            && *when == modified
        {
            return texture.clone();
        }
        let texture = image::open(&path).ok().map(|picture| {
            let picture = picture.to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            ctx.load_texture(
                format!("road kind picture {}", path.display()),
                egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw()),
                egui::TextureOptions::LINEAR,
            )
        });
        self.pictures.insert(path, (modified, texture.clone()));
        texture
    }
}

/// The Name and picture dialog, while it's open: for a new kind, or for
/// one being renamed or given another picture.
#[derive(Clone, Debug, Default)]
pub(crate) struct KindDraft {
    /// The kind being changed (`None`: a new one, from the panel's
    /// options).
    pub editing: Option<String>,
    pub name: String,
    pub icon: KindIcon,
    /// A picture picked from the computer, not yet copied in.
    pub picked: Option<PathBuf>,
    /// The icon search.
    pub search: String,
    pub error: Option<String>,
}

/// What the Roads panel asks of the user's kinds this frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum KindAsk {
    Pick(String),
    NewKind,
    Edit(String),
    Duplicate(String),
    Export(String),
    Delete(String),
    ConfirmDelete(String),
    CancelDelete,
    Keep(String),
    Import,
    MakeSelected(String),
    SaveChanges(String),
    UpdateRoads(String),
    LeaveRoads,
    CopySelected,
}

/// A kind's card on `painter` in `rect`: its drawing, icon or picture.
pub(crate) fn draw_card(
    painter: &egui::Painter,
    rect: Rect,
    kind: &RoadKind,
    picture: Option<&egui::TextureHandle>,
) {
    match &kind.icon {
        KindIcon::Drawn => super::road_pictures::draw_road(painter, rect, |name| kind.value(name)),
        KindIcon::Symbol { icon, color } => draw_symbol(painter, rect, icon, *color),
        KindIcon::Picture { .. } => match picture {
            Some(texture) => draw_picture(painter, rect, texture),
            // Its file is missing: its drawing instead.
            None => super::road_pictures::draw_road(painter, rect, |name| kind.value(name)),
        },
    }
}

/// The editor's icon `icon` in white on a tile of `color`.
pub(crate) fn draw_symbol(painter: &egui::Painter, rect: Rect, icon: &str, color: [u8; 3]) {
    let fill = Color32::from_rgb(color[0], color[1], color[2]);
    painter.rect_filled(rect.shrink(2.0), 8.0, fill);
    let glyph = icon_glyph(icon).unwrap_or(crate::theme::icons::ROAD_HORIZON);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::proportional(rect.height() * 0.6),
        Color32::WHITE,
    );
}

/// `texture` filling `rect`, cropped to its shape, with rounded corners.
pub(crate) fn draw_picture(painter: &egui::Painter, rect: Rect, texture: &egui::TextureHandle) {
    let rect = rect.shrink(2.0);
    let [w, h] = texture.size();
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let (aspect, wanted) = (w / h, rect.width() / rect.height());
    // The middle of the picture, as wide or as tall as it can be.
    let uv = if aspect > wanted {
        let cut = (1.0 - wanted / aspect) / 2.0;
        Rect::from_min_max(egui::pos2(cut, 0.0), egui::pos2(1.0 - cut, 1.0))
    } else {
        let cut = (1.0 - aspect / wanted) / 2.0;
        Rect::from_min_max(egui::pos2(0.0, cut), egui::pos2(1.0, 1.0 - cut))
    };
    painter.image(texture.id(), rect, uv, Color32::WHITE);
}

/// The built-in kind a road in the scene most likely started as, when
/// its settings no longer match one: by what it's laid in, its curbs and
/// median, and how wide it is.
fn likely_base(path: &axcenity_core::Instance) -> PathPreset {
    let item = |name: &str| match path.property(name) {
        Some(Value::EnumItem(item)) => item.item.clone(),
        _ => String::new(),
    };
    let on = |name: &str| path.property(name) == Some(&Value::Bool(true));
    let width = path
        .property("Width")
        .and_then(Value::as_number)
        .unwrap_or(8.0);
    let text = |name: &str| {
        path.property(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    match item("Surface").as_str() {
        "Asphalt" if on("MedianBarrier") => PathPreset::Highway,
        "Asphalt" if on("Curbs") => PathPreset::Street,
        "Asphalt" => PathPreset::Road,
        "Cobblestone" => PathPreset::CobblestoneStreet,
        "Concrete" if width >= 9.0 => PathPreset::Alley,
        "Concrete" => PathPreset::ConcretePath,
        "Planks" => PathPreset::Boardwalk,
        "Track" => {
            let number = |name: &str| path.property(name).and_then(Value::as_number);
            match item("Ties").as_str() {
                _ if number("Tracks").unwrap_or(1.0) >= 2.0 => PathPreset::DoubleTrack,
                "Wood" if number("RailRust").unwrap_or(0.0) >= 0.5 => PathPreset::Siding,
                "Wood" => PathPreset::BranchLine,
                _ => PathPreset::Railway,
            }
        }
        _ if text("Layer") == "Dirt" && width >= 8.0 => PathPreset::DirtRoad,
        _ if text("Layer") == "Dirt" => PathPreset::Trail,
        _ if width >= 8.0 => PathPreset::GravelRoad,
        _ => PathPreset::Footpath,
    }
}

/// A unique name for a copy of `name` among `taken`: "Avenue 2".
fn copy_name(name: &str, taken: &[String]) -> String {
    (2..)
        .map(|n| format!("{name} {n}"))
        .find(|candidate| !taken.iter().any(|t| t.eq_ignore_ascii_case(candidate)))
        .unwrap_or_else(|| name.to_owned())
}

/// Why `name` can't be a kind's name, among `taken` (other kinds').
fn name_problem(name: &str, taken: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(tr("Give the kind a name.").to_owned());
    }
    if PathPreset::ALL
        .into_iter()
        .any(|preset| super::road_preset_label(preset).eq_ignore_ascii_case(name))
    {
        return Some(tr("A built-in kind has that name. Pick another.").to_owned());
    }
    if taken.iter().any(|t| t.eq_ignore_ascii_case(name)) {
        return Some(tr("You have a kind with that name already. Pick another.").to_owned());
    }
    None
}

impl EditorApp {
    /// The editor's own folder of road kinds: the editor's data folder,
    /// beside its templates.
    pub fn default_road_kinds_folder() -> Option<PathBuf> {
        eframe::storage_dir(crate::APP_ID).map(|data| data.join("Road Kinds"))
    }

    /// Where the user's road kinds are saved and read from. Tests point it
    /// at a folder of their own.
    pub fn set_road_kinds_folder(&mut self, folder: Option<PathBuf>) {
        self.road_kinds.folder = folder;
        self.read_road_kinds();
    }

    /// The open project's folder.
    fn kinds_project_folder(&self) -> Option<PathBuf> {
        self.project.as_ref().map(|project| project.folder.clone())
    }

    /// Reads the user's and the project's kinds again.
    pub(super) fn read_road_kinds(&mut self) {
        let project = self.kinds_project_folder();
        self.road_kinds.read(project.as_deref());
    }

    /// The own kind the Roads panel's options are of, if any.
    pub(super) fn own_road_kind(&self) -> Option<&RoadKind> {
        self.road_kinds.get(self.road_kind.as_deref()?)
    }

    /// The name the Roads panel calls the next road's kind by.
    pub(super) fn road_kind_label(&self) -> String {
        match self.own_road_kind() {
            Some(kind) => kind.name.clone(),
            None => super::road_preset_label(self.road_options.kind).to_owned(),
        }
    }

    /// A built-in kind's card was clicked: draw it.
    pub(super) fn pick_built_in_kind(&mut self, preset: PathPreset) {
        let was_own = self.road_kind.take().is_some();
        if self.road_tool != Some(preset) {
            self.toggle_road_tool(preset);
        }
        if was_own {
            self.road_options = RoadOptions::of(preset);
        }
    }

    /// An own kind's card was clicked: draw it (or stop, when it's being
    /// drawn already).
    pub(super) fn pick_own_kind(&mut self, id: &str) {
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return;
        };
        let base = kind.base();
        if self.road_tool == Some(base) && self.road_kind.as_deref() == Some(id) {
            self.toggle_road_tool(base);
            return;
        }
        if self.road_tool == Some(base) {
            self.viewport.road_tool.stop();
            self.stop_laying();
        } else {
            self.toggle_road_tool(base);
        }
        self.road_kind = Some(kind.id.clone());
        self.road_options = kind.options();
    }

    /// After the Roads panel's options were set on the new road `path` of
    /// `preset`: the material of the surface they lay where it isn't the
    /// kind's own, the ground layer they paint, and, for an own kind, the
    /// road's link to it (and a copy of it in the project).
    pub(super) fn finish_road_options(&mut self, path: InstanceId, preset: PathPreset) {
        let options = self.road_options.clone();
        if options.surface != preset.surface() {
            let variant = self.surface_variant(options.surface).unwrap_or_default();
            let _ = self
                .world
                .set_property(path, "SurfaceMaterialVariant", Value::String(variant));
        }
        if !options.paved() && !preset.layers().contains(&options.layer.as_str()) {
            self.add_path_layers(match options.layer.as_str() {
                "Dirt" => PathPreset::DirtRoad,
                _ => PathPreset::GravelRoad,
            });
        }
        if let Some((options, variant)) = &self.road_variant
            && *options == self.road_options
        {
            let _ = self.world.set_property(
                path,
                "SurfaceMaterialVariant",
                Value::String(variant.clone()),
            );
        }
        if let Some(kind) = self.own_road_kind().cloned()
            && kind.base() == preset
        {
            let _ = self
                .world
                .set_attribute(path, ATTRIBUTE, Some(Value::String(kind.id.clone())));
            self.copy_kind_into_project(&kind);
        }
    }

    /// Writes `kind` into the open project, so the project lists it on
    /// another computer too.
    fn copy_kind_into_project(&mut self, kind: &RoadKind) {
        let Some(project) = self.kinds_project_folder() else {
            return;
        };
        let from = self.road_kinds.folder_of(kind, Some(&project));
        let folder = project.join(PROJECT_FOLDER);
        if from.as_deref() == Some(folder.as_path()) {
            return;
        }
        if let Err(error) = write_kind(&folder, kind, from.as_deref()) {
            self.output.warning(format!(
                "The road kind \"{}\" couldn't be copied into the project: {error}.",
                kind.name
            ));
        }
    }

    /// Sets the TerrainPath `path` up as `kind` (no undo step), linked to
    /// it.
    fn set_up_as_own_kind(&mut self, path: InstanceId, kind: &RoadKind) {
        let base = kind.base();
        // Its lines changed along a stretch are its own (tied to its
        // Spline points): they stay, over the kind's whole-line changes.
        let stretches: Vec<_> = match self
            .world
            .get(path)
            .and_then(|p| p.property("LineMarkings"))
        {
            Some(Value::String(text)) => lane_lines::parse(text)
                .into_iter()
                .filter(|mark| !mark.is_whole())
                .collect(),
            _ => Vec::new(),
        };
        self.set_up_path(path, base);
        for (name, value) in kind.properties() {
            let value = match (name.as_str(), value) {
                ("LineMarkings", Value::String(whole)) if !stretches.is_empty() => {
                    let mut marks = lane_lines::parse(&whole);
                    marks.extend(stretches.iter().cloned());
                    Value::String(lane_lines::write(&marks))
                }
                (_, value) => value,
            };
            let _ = self.world.set_property(path, &name, value);
        }
        let saved = std::mem::replace(&mut self.road_options, kind.options());
        let saved_kind = self.road_kind.replace(kind.id.clone());
        let known = self.road_kinds.get(&kind.id).is_some();
        if !known {
            self.road_kinds.mine.push(kind.clone());
        }
        self.finish_road_options(path, base);
        if !known {
            self.road_kinds.mine.retain(|k| k.id != kind.id);
        }
        self.road_options = saved;
        self.road_kind = saved_kind;
    }

    /// The roads in the scene drawn as the kind `id`.
    pub(super) fn roads_made_as(&self, id: &str) -> Vec<InstanceId> {
        self.world
            .all_below(self.world.workspace(), |class| {
                class == ClassName::TerrainPath
            })
            .into_iter()
            .filter(|&path| {
                self.world.get(path).and_then(|p| p.attribute(ATTRIBUTE))
                    == Some(&Value::String(id.to_owned()))
            })
            .collect()
    }

    /// The selected roads: selected TerrainPaths, and those of selected
    /// Splines.
    pub(super) fn selected_roads(&self) -> Vec<InstanceId> {
        let mut roads = Vec::new();
        for &id in &self.selection {
            let Some(instance) = self.world.get(id) else {
                continue;
            };
            match instance.class() {
                ClassName::TerrainPath => roads.push(id),
                ClassName::Spline => {
                    roads.extend(instance.children().iter().copied().filter(|&child| {
                        self.world
                            .get(child)
                            .is_some_and(|c| c.class() == ClassName::TerrainPath)
                    }))
                }
                _ => {}
            }
        }
        roads.dedup();
        roads
    }

    /// Saves the Roads panel's options as a new kind called `name`, with
    /// `icon` (a picture from `picked`, copied in), and draws it next.
    pub(super) fn save_new_road_kind(
        &mut self,
        name: &str,
        icon: KindIcon,
        picked: Option<&Path>,
    ) -> Result<String, String> {
        let Some(folder) = self.road_kinds.folder.clone() else {
            return Err(tr("This computer has no folder for the editor's data.").to_owned());
        };
        let taken: Vec<String> = self.road_kinds.all().map(|k| k.name.clone()).collect();
        if let Some(problem) = name_problem(name, &taken) {
            return Err(problem);
        }
        let mut kind = RoadKind::new(name, &self.road_options, icon);
        if let Some(source) = picked {
            let file = write_picture(&folder, &kind.id, source)?;
            kind.icon = KindIcon::Picture { file };
        }
        write_kind(&folder, &kind, None)?;
        self.read_road_kinds();
        self.road_kind = Some(kind.id.clone());
        self.toasts.success(tr_args(
            "Saved \"{kind}\" in My kinds",
            &[("kind", &kind.name)],
        ));
        self.output.info(tr_args(
            "Saved the road kind \"{kind}\". It's under My kinds in the Roads panel, in every \
             project: click it to draw it.",
            &[("kind", &kind.name)],
        ));
        Ok(kind.id)
    }

    /// Saves `kind` as the user's (its files into their folder, and into
    /// the project when it has a copy there).
    fn store_kind(&mut self, kind: &RoadKind, picked: Option<&Path>) -> Result<(), String> {
        let Some(folder) = self.road_kinds.folder.clone() else {
            return Err(tr("This computer has no folder for the editor's data.").to_owned());
        };
        let project = self.kinds_project_folder();
        let mut kind = kind.clone();
        let from = self
            .road_kinds
            .get(&kind.id)
            .and_then(|k| self.road_kinds.folder_of(k, project.as_deref()));
        if let Some(source) = picked {
            kind.icon = KindIcon::Picture {
                file: write_picture(&folder, &kind.id, source)?,
            };
            write_kind(&folder, &kind, None)?;
        } else {
            write_kind(&folder, &kind, from.as_deref())?;
        }
        if let Some(project) = project {
            let theirs = project.join(PROJECT_FOLDER);
            if theirs.join(kind.file_name()).exists() {
                write_kind(&theirs, &kind, Some(&folder))?;
            }
        }
        self.read_road_kinds();
        Ok(())
    }

    /// Renames the kind `id` and gives it `icon` (a picture from `picked`).
    pub(super) fn change_road_kind(
        &mut self,
        id: &str,
        name: &str,
        icon: KindIcon,
        picked: Option<&Path>,
    ) -> Result<(), String> {
        let Some(mut kind) = self.road_kinds.get(id).cloned() else {
            return Err(tr("That kind isn't there any more.").to_owned());
        };
        let taken: Vec<String> = self
            .road_kinds
            .all()
            .filter(|k| k.id != id)
            .map(|k| k.name.clone())
            .collect();
        if let Some(problem) = name_problem(name, &taken) {
            return Err(problem);
        }
        let old_picture = match &kind.icon {
            KindIcon::Picture { file } => Some(file.clone()),
            _ => None,
        };
        kind.name = name.trim().to_owned();
        kind.icon = icon;
        self.store_kind(&kind, picked)?;
        // A picture it no longer shows.
        let kept = matches!(self.road_kinds.get(id).map(|k| &k.icon), Some(KindIcon::Picture { file }) if Some(file) == old_picture.as_ref());
        if let (Some(file), false, Some(folder)) = (old_picture, kept, &self.road_kinds.folder) {
            let _ = fs::remove_file(folder.join(file));
        }
        Ok(())
    }

    /// Saves the Roads panel's options into the own kind they're of, and
    /// asks whether to update the roads drawn as it.
    pub(super) fn save_road_kind_changes(&mut self) -> Result<(), String> {
        let Some(mut kind) = self.own_road_kind().cloned() else {
            return Err(tr("That kind isn't there any more.").to_owned());
        };
        kind.set_options(&self.road_options);
        self.store_kind(&kind, None)?;
        self.toasts.success(tr_args(
            "Saved the changes to \"{kind}\"",
            &[("kind", &kind.name)],
        ));
        self.road_kind_update = (!self.roads_made_as(&kind.id).is_empty()).then(|| kind.id.clone());
        Ok(())
    }

    /// Sets every road drawn as the kind `id` up as it is now, as one undo
    /// step. Returns how many.
    pub(super) fn update_roads_made_as(&mut self, id: &str) -> usize {
        self.road_kind_update = None;
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return 0;
        };
        let roads = self.roads_made_as(id);
        if roads.is_empty() || self.playing() {
            return 0;
        }
        let before = self.world.clone();
        let laid = self.laid_ground(&roads);
        for &road in &roads {
            self.set_up_as_own_kind(road, &kind);
        }
        self.lay_changed_ground(&laid);
        self.history.record_world(
            &mut self.world,
            format!("Update {} {}", roads.len(), kind.name),
            before,
        );
        self.generate_frame();
        roads.len()
    }

    /// Makes the selected roads the kind `id`, as one undo step.
    pub(super) fn make_selected_roads(&mut self, id: &str) -> usize {
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return 0;
        };
        let roads = self.selected_roads();
        if roads.is_empty() || self.playing() {
            return 0;
        }
        let before = self.world.clone();
        let laid = self.laid_ground(&roads);
        for &road in &roads {
            self.set_up_as_own_kind(road, &kind);
        }
        self.lay_changed_ground(&laid);
        let label = match roads.as_slice() {
            [one] => {
                let name = self
                    .world
                    .get(*one)
                    .and_then(|p| p.parent())
                    .and_then(|s| self.world.get(s))
                    .map(|s| s.name().to_owned())
                    .unwrap_or_default();
                format!("Make {name} a {}", kind.name)
            }
            many => format!("Make {} Roads a {}", many.len(), kind.name),
        };
        self.history.record_world(&mut self.world, label, before);
        self.generate_frame();
        roads.len()
    }

    /// The Roads panel's options become the selected road's, to draw more
    /// like it or save it as a kind.
    pub(super) fn copy_selected_road_options(&mut self) -> bool {
        let Some(&road) = self.selected_roads().first() else {
            return false;
        };
        let Some(name) = self.copy_road_options(road) else {
            return false;
        };
        self.output.info(tr_args(
            "The Roads panel's options are now {road}'s. Draw with them, or save them as your \
             own kind.",
            &[("road", &name)],
        ));
        true
    }

    /// The Roads panel's options and kind become the road `road`'s (its
    /// TerrainPath), surface look included; gives its Spline's name.
    pub(super) fn copy_road_options(&mut self, road: InstanceId) -> Option<String> {
        let path = self.world.get(road)?;
        let linked = match path.attribute(ATTRIBUTE) {
            Some(Value::String(id)) => self.road_kinds.get(id).cloned(),
            _ => None,
        };
        let base = linked
            .as_ref()
            .map(RoadKind::base)
            .or_else(|| PathPreset::of(path))
            .unwrap_or_else(|| likely_base(path));
        let options = RoadOptions::from_values(base, |name| path.property(name).cloned());
        let name = path
            .parent()
            .and_then(|s| self.world.get(s))
            .map(|s| s.name().to_owned())
            .unwrap_or_default();
        // The editor sets the surface's look itself (`set_up_path`), so
        // the road's own is kept for roads drawn with these options.
        let variant = match path.property("SurfaceMaterialVariant") {
            Some(Value::String(variant)) => Some(variant.clone()),
            _ => None,
        };
        self.pick_built_in_kind(base);
        self.road_kind = linked.map(|kind| kind.id);
        self.road_variant = variant.map(|variant| (options.clone(), variant));
        self.road_options = options;
        Some(name)
    }

    /// Makes a copy of the kind `id` called "<name> 2", and draws it next.
    pub(super) fn duplicate_road_kind(&mut self, id: &str) -> Result<String, String> {
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return Err(tr("That kind isn't there any more.").to_owned());
        };
        let Some(folder) = self.road_kinds.folder.clone() else {
            return Err(tr("This computer has no folder for the editor's data.").to_owned());
        };
        let taken: Vec<String> = self.road_kinds.all().map(|k| k.name.clone()).collect();
        let mut copy = kind.clone();
        copy.name = copy_name(&kind.name, &taken);
        copy.id = new_id(&copy.name);
        let from = self
            .road_kinds
            .folder_of(&kind, self.kinds_project_folder().as_deref());
        if let KindIcon::Picture { file } = &kind.icon
            && let Some(from) = &from
        {
            let new_file = format!("{}.png", copy.id);
            fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            fs::copy(from.join(file), folder.join(&new_file)).map_err(|error| error.to_string())?;
            copy.icon = KindIcon::Picture { file: new_file };
        }
        write_kind(&folder, &copy, None)?;
        self.read_road_kinds();
        self.pick_own_kind(&copy.id);
        Ok(copy.id)
    }

    /// Deletes the kind `id` from the user's kinds and the project's list.
    /// Roads drawn as it keep their look: only their link is left without
    /// a kind.
    pub(super) fn delete_road_kind(&mut self, id: &str) {
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return;
        };
        if let Some(folder) = &self.road_kinds.folder {
            remove_kind(folder, &kind);
        }
        if let Some(project) = self.kinds_project_folder() {
            remove_kind(&project.join(PROJECT_FOLDER), &kind);
        }
        if self.road_kind.as_deref() == Some(id) {
            self.road_kind = None;
        }
        self.read_road_kinds();
        self.toasts.success(tr_args(
            "Deleted the road kind \"{kind}\"",
            &[("kind", &kind.name)],
        ));
    }

    /// Writes the kind `id` to `file` (and its picture beside it), to send
    /// to someone or keep.
    pub(super) fn export_road_kind(&mut self, id: &str, file: &Path) -> Result<(), String> {
        let Some(mut kind) = self.road_kinds.get(id).cloned() else {
            return Err(tr("That kind isn't there any more.").to_owned());
        };
        let folder = file.parent().unwrap_or(Path::new("."));
        if let KindIcon::Picture { file: picture } = &kind.icon
            && let Some(from) = self
                .road_kinds
                .folder_of(&kind, self.kinds_project_folder().as_deref())
        {
            let stem = file
                .file_name()
                .map(|n| n.to_string_lossy().trim_end_matches(KIND_FILE).to_owned())
                .unwrap_or_else(|| kind.id.clone());
            let new_file = format!("{stem}.png");
            let _ = fs::copy(from.join(picture), folder.join(&new_file));
            kind.icon = KindIcon::Picture { file: new_file };
        }
        let text = serde_json::to_string_pretty(&kind).map_err(|error| error.to_string())?;
        fs::write(file, text + "\n").map_err(|error| error.to_string())
    }

    /// Adds the kinds in `files` to the user's (one with the same id is
    /// replaced: it's the same kind, newer or older). Returns their names.
    pub(super) fn import_road_kinds(&mut self, files: &[PathBuf]) -> Vec<String> {
        let Some(folder) = self.road_kinds.folder.clone() else {
            self.output
                .error(tr("This computer has no folder for the editor's data."));
            return Vec::new();
        };
        let mut names = Vec::new();
        for file in files {
            let from = file.parent().map(Path::to_path_buf);
            let read = read_kind(file).and_then(|mut kind| {
                // Its picture under its id, as every kind's.
                if let (KindIcon::Picture { file: picture }, Some(from)) = (&kind.icon, &from) {
                    let source = from.join(picture);
                    kind.icon = match write_picture(&folder, &kind.id, &source) {
                        Ok(file) => KindIcon::Picture { file },
                        Err(_) => KindIcon::Drawn,
                    };
                }
                write_kind(&folder, &kind, None).map(|()| kind)
            });
            match read {
                Ok(kind) => names.push(kind.name),
                Err(error) => self.output.error(format!(
                    "The road kind in `{}` couldn't be added: {error}.",
                    file.display()
                )),
            }
        }
        self.read_road_kinds();
        if !names.is_empty() {
            self.toasts.success(tr_args(
                "Added {kinds} to My kinds",
                &[("kinds", &names.join(", "))],
            ));
        }
        names
    }

    /// The kind `id`, the project's, becomes one of the user's.
    pub(super) fn keep_road_kind(&mut self, id: &str) -> Result<(), String> {
        let Some(kind) = self.road_kinds.get(id).cloned() else {
            return Err(tr("That kind isn't there any more.").to_owned());
        };
        self.store_kind(&kind, None)
    }

    /// Opens the Name and picture dialog for a new kind from the panel's
    /// options, or for the kind `id`.
    pub(super) fn open_kind_draft(&mut self, id: Option<&str>) {
        self.road_kind_draft = Some(match id.and_then(|id| self.road_kinds.get(id)) {
            Some(kind) => KindDraft {
                editing: Some(kind.id.clone()),
                name: kind.name.clone(),
                icon: kind.icon.clone(),
                ..KindDraft::default()
            },
            None => KindDraft {
                name: match self.own_road_kind() {
                    Some(kind) => {
                        let taken: Vec<String> =
                            self.road_kinds.all().map(|k| k.name.clone()).collect();
                        copy_name(&kind.name, &taken)
                    }
                    None => String::new(),
                },
                ..KindDraft::default()
            },
        });
    }

    /// Does what the Roads panel asked of the user's kinds.
    pub(super) fn road_kind_ask(&mut self, ask: KindAsk) {
        let report = |app: &mut EditorApp, result: Result<(), String>| {
            if let Err(error) = result {
                app.output.error(error);
            }
        };
        match ask {
            KindAsk::Pick(id) => self.pick_own_kind(&id),
            KindAsk::NewKind => self.open_kind_draft(None),
            KindAsk::Edit(id) => self.open_kind_draft(Some(&id)),
            KindAsk::Duplicate(id) => {
                let result = self.duplicate_road_kind(&id).map(|_| ());
                report(self, result);
            }
            KindAsk::Export(id) => {
                let Some(kind) = self.road_kinds.get(&id) else {
                    return;
                };
                if let Some(file) = rfd::FileDialog::new()
                    .set_title(tr("Export road kind"))
                    .set_file_name(format!("{}{KIND_FILE}", kind.name))
                    .add_filter(tr("Road kinds"), &["json"])
                    .save_file()
                {
                    let result = self.export_road_kind(&id, &file);
                    if result.is_ok() {
                        self.output.info(tr_args(
                            "Exported the road kind to `{file}`. Import it in the Roads panel \
                             on another computer.",
                            &[("file", &file.display())],
                        ));
                    }
                    report(self, result);
                }
            }
            KindAsk::Delete(id) => self.road_kind_deleting = Some(id),
            KindAsk::ConfirmDelete(id) => {
                self.road_kind_deleting = None;
                self.delete_road_kind(&id);
            }
            KindAsk::CancelDelete => self.road_kind_deleting = None,
            KindAsk::Keep(id) => {
                let result = self.keep_road_kind(&id);
                report(self, result);
            }
            KindAsk::Import => {
                if let Some(files) = rfd::FileDialog::new()
                    .set_title(tr("Import road kinds"))
                    .add_filter(tr("Road kinds"), &["json"])
                    .pick_files()
                {
                    self.import_road_kinds(&files);
                }
            }
            KindAsk::MakeSelected(id) => {
                self.make_selected_roads(&id);
            }
            KindAsk::SaveChanges(_) => {
                let result = self.save_road_kind_changes();
                report(self, result);
            }
            KindAsk::UpdateRoads(id) => {
                let count = self.update_roads_made_as(&id);
                if count > 0 {
                    self.toasts.success(tr_args(
                        "Updated {count} roads",
                        &[("count", &count.to_string())],
                    ));
                }
            }
            KindAsk::LeaveRoads => self.road_kind_update = None,
            KindAsk::CopySelected => {
                self.copy_selected_road_options();
            }
        }
    }

    /// The Roads panel's My kinds: the user's cards and the project's,
    /// a card to save a new one, and what can be done to the one picked.
    pub(super) fn own_kinds_section(
        &mut self,
        ui: &mut egui::Ui,
        playing: bool,
    ) -> Option<KindAsk> {
        let project = self.kinds_project_folder();
        self.road_kinds.read_if_needed(project.as_deref());
        crate::widgets::section_label(ui, tr("My kinds"));
        let mut ask = None;
        let kinds: Vec<RoadKind> = self.road_kinds.all().cloned().collect();
        if kinds.is_empty() {
            ui.label(
                egui::RichText::new(tr(
                    "Change the options below, then save them as your own kind: it gets a name \
                     and a picture of your choosing, and is here in every project.",
                ))
                .color(theme::palette(ui.ctx()).text_weak),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for kind in &kinds {
                let on = self.road_kind.as_deref() == Some(kind.id.as_str());
                let drawing = on && self.road_tool == Some(kind.base());
                let picture = self.road_kinds.picture(ui.ctx(), kind, project.as_deref());
                let mine = self.road_kinds.is_mine(&kind.id);
                let response = super::option_pictures::card(
                    ui,
                    drawing,
                    &kind.name,
                    super::road_panel::KIND_PICTURE,
                    super::road_panel::KIND_CARD_WIDTH,
                    |painter, rect, _| {
                        draw_card(painter, rect, kind, picture.as_ref());
                        if playing {
                            painter.rect_filled(
                                rect.expand(6.0),
                                6.0,
                                Color32::from_black_alpha(120),
                            );
                        }
                    },
                );
                let width = lengths::text(f64::from(kind.options().overall_width()));
                let mut tip = format!(
                    "{}\n{}\n{}",
                    kind.name,
                    tr_args(
                        "Your own kind, based on {kind}.",
                        &[("kind", &super::road_preset_label(kind.base()))]
                    ),
                    tr_args("{width} wide, edge to edge.", &[("width", &width)]),
                );
                if !mine {
                    tip.push('\n');
                    tip.push_str(tr(
                        "From this project: drawn on another computer. Keep it to have it in \
                         every project.",
                    ));
                }
                tip.push('\n');
                tip.push_str(tr("Right-click for more."));
                let response = response.on_hover_text(tip);
                if response.clicked() && !playing {
                    ask = Some(KindAsk::Pick(kind.id.clone()));
                }
                response.context_menu(|ui| {
                    if let Some(picked) = kind_menu(ui, &kind.id, mine, !playing) {
                        ask = Some(picked);
                        ui.close();
                    }
                });
            }
            // A card to save the options below as a new kind.
            let new = super::option_pictures::card(
                ui,
                false,
                tr("New kind…"),
                super::road_panel::KIND_PICTURE,
                super::road_panel::KIND_CARD_WIDTH,
                |painter, rect, _| {
                    let colors = theme::palette(painter.ctx());
                    painter.rect_stroke(
                        rect.shrink(4.0),
                        8.0,
                        egui::Stroke::new(1.5, colors.text_weak),
                        egui::StrokeKind::Inside,
                    );
                    painter.text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        crate::theme::icons::PLUS,
                        egui::FontId::proportional(crate::theme::type_scale::DISPLAY),
                        colors.text_secondary,
                    );
                },
            );
            if new
                .on_hover_text(tr(
                    "Save the options below as your own kind of road, with a name and a picture \
                     of your choosing.",
                ))
                .clicked()
                && !playing
            {
                ask = Some(KindAsk::NewKind);
            }
        });
        // What can be done to the kind picked.
        if let Some(kind) = self.own_road_kind().cloned() {
            let mine = self.road_kinds.is_mine(&kind.id);
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                if let Some(picked) = kind_buttons(ui, &kind.id, mine, !playing) {
                    ask = Some(picked);
                }
            });
            let selected = self.selected_roads().len();
            if selected > 0
                && ui
                    .add_enabled(
                        !playing,
                        egui::Button::new(match selected {
                            1 => {
                                tr_args("Set the selected road to {kind}", &[("kind", &kind.name)])
                            }
                            n => tr_args(
                                "Set the {count} selected roads to {kind}",
                                &[("count", &n.to_string()), ("kind", &kind.name)],
                            ),
                        }),
                    )
                    .tip(tr(
                        "Set the selected roads up as this kind, as one undo step.",
                    ))
                    .clicked()
            {
                ask = Some(KindAsk::MakeSelected(kind.id.clone()));
            }
            if self.road_kind_deleting.as_deref() == Some(kind.id.as_str()) {
                ui.add_space(4.0);
                let colors = theme::palette(ui.ctx());
                ui.label(
                    egui::RichText::new(tr_args(
                        "Delete \"{kind}\"? Roads drawn as it keep their look.",
                        &[("kind", &kind.name)],
                    ))
                    .color(colors.warning),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add(crate::widgets::button(
                            crate::widgets::Role::Danger,
                            Some(crate::theme::icons::TRASH),
                            tr("Delete"),
                            &colors,
                        ))
                        .clicked()
                    {
                        ask = Some(KindAsk::ConfirmDelete(kind.id.clone()));
                    }
                    if ui.button(tr("Keep it")).clicked() {
                        ask = Some(KindAsk::CancelDelete);
                    }
                });
            }
        }
        ui.horizontal(|ui| {
            if ui
                .add_enabled(
                    !playing,
                    egui::Button::new(crate::theme::with_icon(
                        crate::theme::icons::DOWNLOAD_SIMPLE,
                        tr("Import…"),
                    )),
                )
                .tip(tr(
                    "Add road kinds someone exported (.roadkind.json files) to My kinds.",
                ))
                .clicked()
            {
                ask = Some(KindAsk::Import);
            }
        });
        ask
    }

    /// The buttons under the Roads panel's options: save them into the own
    /// kind they're of or back to it, back to a built-in kind's own, save
    /// as a new kind, or take the selected road's.
    pub(super) fn kind_option_buttons(
        &mut self,
        ui: &mut egui::Ui,
        options: &mut RoadOptions,
        playing: bool,
    ) -> Option<KindAsk> {
        let mut ask = None;
        let colors = theme::palette(ui.ctx());
        let own = self.own_road_kind().cloned();
        ui.horizontal_wrapped(|ui| match &own {
            Some(kind) => {
                let saved = kind.options();
                if *options != saved {
                    if ui
                        .add_enabled(
                            !playing,
                            crate::widgets::button(
                                crate::widgets::Role::Primary,
                                Some(crate::theme::icons::FLOPPY_DISK),
                                &tr_args("Save changes to {kind}", &[("kind", &kind.name)]),
                                &colors,
                            ),
                        )
                        .tip(tr(
                            "Save these options into your kind. Roads drawn as it before stay \
                             as they are until you update them.",
                        ))
                        .clicked()
                    {
                        ask = Some(KindAsk::SaveChanges(kind.id.clone()));
                    }
                    if ui
                        .button(tr("Back to its saved options"))
                        .tip(tr_args(
                            "Set every option back to {kind}'s, as it was saved.",
                            &[("kind", &kind.name)],
                        ))
                        .clicked()
                    {
                        *options = saved;
                    }
                }
            }
            None => {
                let kind = options.kind;
                if *options != RoadOptions::of(kind)
                    && ui
                        .button(tr("Back to its own options"))
                        .tip(tr_args(
                            "Set every option back to the {kind}'s own.",
                            &[("kind", &super::road_preset_label(kind))],
                        ))
                        .clicked()
                {
                    *options = RoadOptions::of(kind);
                }
            }
        });
        if let Some(id) = self.road_kind_update.clone()
            && let Some(kind) = self.road_kinds.get(&id).cloned()
        {
            let count = self.roads_made_as(&id).len();
            ui.add_space(4.0);
            ui.label(tr_args(
                "{count} roads here were drawn as {kind} before. Update them to match?",
                &[("count", &count.to_string()), ("kind", &kind.name)],
            ));
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        !playing,
                        crate::widgets::button(
                            crate::widgets::Role::Primary,
                            Some(crate::theme::icons::ARROWS_CLOCKWISE),
                            &tr_args("Update {count} roads", &[("count", &count.to_string())]),
                            &colors,
                        ),
                    )
                    .tip(tr("Set them up as the kind is now, as one undo step."))
                    .clicked()
                {
                    ask = Some(KindAsk::UpdateRoads(id.clone()));
                }
                if ui
                    .button(tr("Leave them"))
                    .tip(tr("They keep their look. Update them any time from here."))
                    .clicked()
                {
                    ask = Some(KindAsk::LeaveRoads);
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !playing,
                    egui::Button::new(crate::theme::with_icon(
                        crate::theme::icons::PLUS,
                        tr("Save as my kind…"),
                    )),
                )
                .tip(tr(
                    "Save these options as your own kind of road, with a name and a picture of \
                     your choosing. It's under My kinds in every project.",
                ))
                .clicked()
            {
                ask = Some(KindAsk::NewKind);
            }
            if !self.selected_roads().is_empty()
                && ui
                    .add_enabled(
                        !playing,
                        egui::Button::new(crate::theme::with_icon(
                            crate::theme::icons::EYEDROPPER,
                            tr("Use the selected road's options"),
                        )),
                    )
                    .tip(tr(
                        "Copy every option from the road selected in the scene, to draw more \
                         like it or save it as your own kind.",
                    ))
                    .clicked()
            {
                ask = Some(KindAsk::CopySelected);
            }
        });
        ask
    }

    /// Draws the Name and picture dialog while it's open.
    pub(super) fn road_kind_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut draft) = self.road_kind_draft.take() else {
            return;
        };
        let editing = draft.editing.clone();
        let preview_kind = match &editing {
            Some(id) => self.road_kinds.get(id).cloned(),
            None => None,
        }
        .unwrap_or_else(|| RoadKind::new(&draft.name, &self.road_options, KindIcon::Drawn));
        let project = self.kinds_project_folder();
        let current_picture = match &draft.icon {
            KindIcon::Picture { .. } if draft.picked.is_none() => {
                let mut shown = preview_kind.clone();
                shown.icon = draft.icon.clone();
                self.road_kinds.picture(ctx, &shown, project.as_deref())
            }
            _ => None,
        };
        let picked_picture = draft.picked.as_ref().and_then(|file| {
            let picture = image::open(file)
                .ok()?
                .thumbnail(PICTURE_SIDE, PICTURE_SIDE);
            let picture = picture.to_rgba8();
            let size = [picture.width() as usize, picture.height() as usize];
            Some(ctx.load_texture(
                format!("road kind picked {}", file.display()),
                egui::ColorImage::from_rgba_unmultiplied(size, picture.as_raw()),
                egui::TextureOptions::LINEAR,
            ))
        });
        let mut picked = None;
        let (choose_file, dismissed) = dialog::modal(
            ctx,
            "road kind",
            dialog::WIDTH + 60.0,
            |ui| {
                let palette = theme::palette(ui.ctx());
                let (title, message) = match &editing {
                    Some(_) => (
                        tr("Name and picture"),
                        tr(
                            "Change its name and the picture on its card. Roads you've drawn with \
                             this kind keep it after a rename.",
                        ),
                    ),
                    None => (
                        tr("Save as my kind"),
                        tr(
                            "Saves the Roads panel's options as a kind of road of your own. It's \
                         under My kinds in every project, and draws like the built-in ones.",
                        ),
                    ),
                };
                dialog::header(
                    ui,
                    crate::theme::icons::ROAD_HORIZON,
                    dialog::Tone::Question,
                    title,
                    Some(message),
                );
                ui.label(egui::RichText::new(tr("Name")).color(palette.text_secondary));
                ui.add(dialog::text_field(&mut draft.name).hint_text(tr("Tree-lined Avenue")));
                ui.add_space(theme::space::S);
                ui.label(egui::RichText::new(tr("Picture")).color(palette.text_secondary));
                let mut choose_file = false;
                ui.horizontal(|ui| {
                let is = |icon: &KindIcon| match icon {
                    KindIcon::Drawn => 0,
                    KindIcon::Symbol { .. } => 1,
                    KindIcon::Picture { .. } => 2,
                };
                let mut shown = if draft.picked.is_some() {
                    2
                } else {
                    is(&draft.icon)
                };
                let was = shown;
                ui.selectable_value(&mut shown, 0, tr("Drawn from its options"))
                    .tip(tr("A block of ground with the road across it, like the built-in kinds' cards."));
                ui.selectable_value(&mut shown, 1, tr("An icon"))
                    .tip(tr("One of the editor's icons, on a color."));
                ui.selectable_value(&mut shown, 2, tr("A picture file"))
                    .tip(tr("A PNG or JPEG from your computer."));
                if shown != was {
                    draft.picked = None;
                    draft.icon = match shown {
                        0 => KindIcon::Drawn,
                        1 => KindIcon::Symbol {
                            icon: "ROAD_HORIZON".to_owned(),
                            color: ICON_COLORS[1],
                        },
                        _ => {
                            choose_file = true;
                            draft.icon.clone()
                        }
                    };
                }
            });
                ui.add_space(theme::space::S);
                ui.horizontal(|ui| {
                    // The card as it will look.
                    let mut kind = preview_kind.clone();
                    kind.name = if draft.name.trim().is_empty() {
                        tr("Your kind").to_owned()
                    } else {
                        draft.name.trim().to_owned()
                    };
                    kind.icon = draft.icon.clone();
                    let picture = picked_picture.as_ref().or(current_picture.as_ref());
                    super::option_pictures::card(
                        ui,
                        false,
                        &kind.name,
                        super::road_panel::KIND_PICTURE,
                        super::road_panel::KIND_CARD_WIDTH,
                        |painter, rect, _| match (&draft.picked, picture) {
                            (Some(_), Some(texture)) => draw_picture(painter, rect, texture),
                            _ => draw_card(painter, rect, &kind, picture),
                        },
                    );
                    let showing_picture =
                        draft.picked.is_some() || matches!(draft.icon, KindIcon::Picture { .. });
                    ui.vertical(|ui| match &mut draft.icon {
                        KindIcon::Symbol { icon, color } if draft.picked.is_none() => {
                            icon_picker(ui, icon, color, &mut draft.search);
                        }
                        _ if showing_picture => {
                            if let Some(file) = &draft.picked {
                                ui.label(
                                    egui::RichText::new(
                                        file.file_name()
                                            .map(|n| n.to_string_lossy().into_owned())
                                            .unwrap_or_default(),
                                    )
                                    .color(palette.text_secondary),
                                );
                            }
                            if ui
                                .button(crate::theme::with_icon(
                                    crate::theme::icons::FOLDER_OPEN,
                                    tr("Choose a picture…"),
                                ))
                                .clicked()
                            {
                                choose_file = true;
                            }
                            ui.label(
                                egui::RichText::new(tr(
                                    "It's copied in, so the file can be moved or deleted later.",
                                ))
                                .color(palette.text_weak),
                            );
                        }
                        _ => {
                            ui.label(
                                egui::RichText::new(tr(
                                    "It shows the road's surface, paint, curbs and sidewalks as \
                                 they're set.",
                                ))
                                .color(palette.text_weak),
                            );
                        }
                    });
                });
                if let Some(error) = &draft.error {
                    ui.add_space(theme::space::S);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(theme::with_icon(
                                crate::theme::icons::WARNING_CIRCLE,
                                error,
                            ))
                            .color(palette.error),
                        )
                        .wrap(),
                    );
                }
                let save = match &editing {
                    Some(_) => tr("Save"),
                    None => tr("Save Kind"),
                };
                picked = dialog::buttons(
                    ui,
                    &[
                        dialog::Button::cancel(),
                        dialog::Button::new(
                            crate::theme::icons::FLOPPY_DISK,
                            save,
                            dialog::Kind::Main,
                        )
                        .enabled(!draft.name.trim().is_empty()),
                    ],
                    dialog::Enter::FromField,
                );
                choose_file
            },
        );
        if choose_file
            && let Some(file) = rfd::FileDialog::new()
                .set_title(tr("Choose a picture for the kind"))
                .add_filter(tr("Pictures"), &["png", "jpg", "jpeg", "bmp", "tga"])
                .pick_file()
        {
            draft.picked = Some(file);
        }
        match picked {
            Some(1) => {
                let name = draft.name.clone();
                let icon = match draft.icon.clone() {
                    // Not chosen yet: drawn.
                    KindIcon::Picture { .. } if draft.picked.is_none() && editing.is_none() => {
                        KindIcon::Drawn
                    }
                    icon => icon,
                };
                let result = match &editing {
                    Some(id) => self.change_road_kind(id, &name, icon, draft.picked.as_deref()),
                    None => self
                        .save_new_road_kind(&name, icon, draft.picked.as_deref())
                        .map(|_| ()),
                };
                if let Err(error) = result {
                    draft.error = Some(error);
                    self.road_kind_draft = Some(draft);
                }
            }
            Some(_) => {}
            None if dismissed => {}
            None => self.road_kind_draft = Some(draft),
        }
    }
}

/// The things to do to the kind `id`, as a context menu's entries.
fn kind_menu(ui: &mut egui::Ui, id: &str, mine: bool, enabled: bool) -> Option<KindAsk> {
    let mut ask = None;
    ui.add_enabled_ui(enabled, |ui| {
        if !mine && ui.button(tr("Keep in My kinds")).clicked() {
            ask = Some(KindAsk::Keep(id.to_owned()));
        }
        if ui.button(tr("Name and picture…")).clicked() {
            ask = Some(KindAsk::Edit(id.to_owned()));
        }
        if ui.button(tr("Duplicate")).clicked() {
            ask = Some(KindAsk::Duplicate(id.to_owned()));
        }
        if ui.button(tr("Export…")).clicked() {
            ask = Some(KindAsk::Export(id.to_owned()));
        }
        ui.separator();
        if ui.button(tr("Delete…")).clicked() {
            ask = Some(KindAsk::Delete(id.to_owned()));
        }
    });
    ask
}

/// The same, as a row of buttons under the cards.
fn kind_buttons(ui: &mut egui::Ui, id: &str, mine: bool, enabled: bool) -> Option<KindAsk> {
    let mut ask = None;
    ui.add_enabled_ui(enabled, |ui| {
        if !mine
            && ui
                .button(tr("Keep"))
                .tip(tr(
                    "It came with this project. Keep it in My kinds to have it in every project.",
                ))
                .clicked()
        {
            ask = Some(KindAsk::Keep(id.to_owned()));
        }
        if ui
            .button(crate::theme::with_icon(
                crate::theme::icons::PENCIL_SIMPLE,
                tr("Name and picture…"),
            ))
            .tip(tr("Rename it, or give it another picture."))
            .clicked()
        {
            ask = Some(KindAsk::Edit(id.to_owned()));
        }
        if ui
            .button(crate::theme::with_icon(
                crate::theme::icons::COPY,
                tr("Duplicate"),
            ))
            .tip(tr("Make a copy of it to change, under a name of its own."))
            .clicked()
        {
            ask = Some(KindAsk::Duplicate(id.to_owned()));
        }
        if ui
            .button(crate::theme::with_icon(
                crate::theme::icons::EXPORT,
                tr("Export…"),
            ))
            .tip(tr(
                "Save it as a file to send to someone, who can import it.",
            ))
            .clicked()
        {
            ask = Some(KindAsk::Export(id.to_owned()));
        }
        if ui
            .button(crate::theme::with_icon(
                crate::theme::icons::TRASH,
                tr("Delete…"),
            ))
            .tip(tr(
                "Take it out of My kinds. Roads drawn as it keep their look.",
            ))
            .clicked()
        {
            ask = Some(KindAsk::Delete(id.to_owned()));
        }
    });
    ask
}

/// The icon choices: a colour, the suggested icons, and a search of the
/// rest.
fn icon_picker(ui: &mut egui::Ui, icon: &mut String, color: &mut [u8; 3], search: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for swatch in ICON_COLORS {
            let (rect, response) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::click());
            let fill = Color32::from_rgb(swatch[0], swatch[1], swatch[2]);
            ui.painter().rect_filled(rect, 4.0, fill);
            if *color == swatch {
                ui.painter().rect_stroke(
                    rect.expand(2.0),
                    5.0,
                    egui::Stroke::new(2.0, theme::palette(ui.ctx()).accent),
                    egui::StrokeKind::Outside,
                );
            }
            if response.on_hover_text(tr("Its color")).clicked() {
                *color = swatch;
            }
        }
    });
    ui.add(
        egui::TextEdit::singleline(search)
            .hint_text(tr("Search all icons"))
            .desired_width(220.0),
    );
    let wanted = search.trim().to_uppercase().replace(' ', "_");
    let names: Vec<&str> = if wanted.is_empty() {
        SUGGESTED_ICONS
            .iter()
            .copied()
            .filter(|name| icon_glyph(name).is_some())
            .collect()
    } else {
        crate::theme::icons::ICONS
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| name.contains(&wanted))
            .take(60)
            .collect()
    };
    egui::ScrollArea::vertical()
        .max_height(132.0)
        .id_salt("road kind icons")
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_max_width(236.0);
                ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                for name in names {
                    let Some(glyph) = icon_glyph(name) else {
                        continue;
                    };
                    let on = icon == name;
                    if ui
                        .selectable_label(
                            on,
                            egui::RichText::new(glyph).size(crate::theme::size::ICON_LARGE),
                        )
                        .on_hover_text(icon_label(name))
                        .clicked()
                    {
                        *icon = name.to_owned();
                    }
                }
            });
        });
}

#[cfg(test)]
#[path = "road_kinds_tests.rs"]
mod tests;
