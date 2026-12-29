//! Your own floor plan presets (stage 7 of the tool comparison plan, as
//! Revit's types and SketchUp's saved components): **Save as Preset**
//! keeps a door, window or opening, a stair or a whole building's look
//! under a name, and its card then sits beside the built-in ones in the
//! Floor Plan panel, to build the selection that way or the next ones the
//! tool adds.
//!
//! A preset is a small JSON file in the project's `presets/floor-plan/`
//! folder, so it travels with the project and can be copied to another:
//! its kind, its name and, per class, the properties it sets. Where
//! things stand is left out (an opening's wall and offset, a stair's ends,
//! base and rise), so a preset only says how something is built. A style
//! keeps what the built-in styles set, read from the building's plan, its
//! first roof, window and room. Applying any of them is one undo step.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use axcenity_core::{ClassName, EnumItem, InstanceId, Value, World};
use axcenity_procedural::floor_plan::{OpeningKind, Plan, Preset, RoofShape, STYLES, StairShape};
use eframe::egui;
use serde_json::{Map, Value as Json};

use super::EditorApp;
use super::option_pictures;
use crate::history::Field;
use crate::properties::Edit;
use crate::theme::{self, icons};
use crate::widgets::Tip;

/// Where a project keeps them.
pub(super) const FOLDER: &str = "presets/floor-plan";
/// The file format, written into every file.
const FORMAT: u64 = 1;
/// The most characters a name keeps.
const LONGEST_NAME: usize = 40;

/// What a preset is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SavedKind {
    Door,
    Window,
    Opening,
    Stairs,
    /// A whole building's look.
    Style,
}

impl SavedKind {
    pub(super) const ALL: [SavedKind; 5] = [
        SavedKind::Door,
        SavedKind::Window,
        SavedKind::Opening,
        SavedKind::Stairs,
        SavedKind::Style,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            SavedKind::Door => "Door",
            SavedKind::Window => "Window",
            SavedKind::Opening => "Opening",
            SavedKind::Stairs => "Stairs",
            SavedKind::Style => "Style",
        }
    }

    fn of_name(name: &str) -> Option<SavedKind> {
        SavedKind::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub(super) fn of_opening(kind: OpeningKind) -> SavedKind {
        match kind {
            OpeningKind::Door => SavedKind::Door,
            OpeningKind::Window => SavedKind::Window,
            OpeningKind::Opening => SavedKind::Opening,
        }
    }

    /// Where the tool's pick for new ones is kept, for the kinds a tool
    /// adds.
    fn slot(self) -> Option<usize> {
        match self {
            SavedKind::Door => Some(0),
            SavedKind::Window => Some(1),
            SavedKind::Opening => Some(2),
            SavedKind::Stairs => Some(3),
            SavedKind::Style => None,
        }
    }
}

/// Properties a preset leaves out: where the thing is, not how it's built.
fn placement(class: ClassName, name: &str) -> bool {
    match class {
        ClassName::PlanOpening => matches!(name, "Wall" | "Offset" | "IsOpen"),
        ClassName::PlanStair => matches!(name, "Start" | "End" | "Base" | "Rise"),
        _ => false,
    }
}

/// One saved preset, as read from its file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SavedPreset {
    pub name: String,
    pub kind: SavedKind,
    /// What it sets, per class.
    pub values: Vec<(ClassName, Vec<(&'static str, Value)>)>,
    pub file: PathBuf,
}

impl SavedPreset {
    /// What it sets on an Instance of `class`.
    pub(super) fn values_for(&self, class: ClassName) -> &[(&'static str, Value)] {
        self.values
            .iter()
            .find(|(c, _)| *c == class)
            .map_or(&[], |(_, values)| values.as_slice())
    }

    fn value(&self, class: ClassName, name: &str) -> Option<&Value> {
        self.values_for(class)
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, value)| value)
    }

    fn item(&self, class: ClassName, name: &str) -> Option<&str> {
        match self.value(class, name)? {
            Value::EnumItem(item) => Some(&item.item),
            _ => None,
        }
    }

    /// The door, window or opening as the panel draws a built-in preset.
    pub(super) fn opening_picture(&self) -> Option<Preset> {
        let kind = SavedKind::ALL
            .into_iter()
            .zip([OpeningKind::Door, OpeningKind::Window, OpeningKind::Opening])
            .find(|(saved, _)| *saved == self.kind)?
            .1;
        // Read back through a scratch plan, so the picture reads the
        // values as a real opening does.
        let mut world = World::new();
        let workspace = world.workspace();
        let plan = world.create(ClassName::FloorPlan).ok()?;
        world.set_parent(plan, Some(workspace)).ok()?;
        let wall = world.create(ClassName::PlanWall).ok()?;
        world.set_parent(wall, Some(plan)).ok()?;
        let _ = world.set_property(
            wall,
            "End",
            Value::Vector2(axcenity_core::Vector2::new(40.0, 0.0)),
        );
        let opening = world.create(ClassName::PlanOpening).ok()?;
        world.set_parent(opening, Some(plan)).ok()?;
        for (name, value) in self.values_for(ClassName::PlanOpening) {
            let _ = world.set_property(opening, name, value.clone());
        }
        let _ = world.set_property(opening, "Wall", Value::Instance(Some(wall)));
        let _ = world.set_property(opening, "Offset", Value::Number(20.0));
        let read = Plan::of(&world, plan)?;
        let o = read.openings.first()?;
        Some(Preset {
            name: "",
            kind,
            width: o.width,
            height: o.height,
            sill: o.sill,
            leaves: o.leaves,
            glazed: o.glazed,
            panes: o.panes,
            operation: o.operation,
            window: o.window,
        })
    }

    /// A stair preset's shape and which way it turns.
    pub(super) fn stair_picture(&self) -> (StairShape, bool) {
        let shape = self
            .item(ClassName::PlanStair, "Shape")
            .and_then(|name| StairShape::ALL.into_iter().find(|s| s.name() == name))
            .unwrap_or(StairShape::Straight);
        let left = self.item(ClassName::PlanStair, "Turn") != Some("Right");
        (shape, left)
    }

    /// A style preset's roof shape, to draw its card.
    pub(super) fn roof_picture(&self) -> RoofShape {
        self.item(ClassName::PlanRoof, "Shape")
            .and_then(|name| RoofShape::ALL.into_iter().find(|s| s.name() == name))
            .unwrap_or(RoofShape::Gable)
    }
}

/// The names a style keeps on `class` (and windows only, of openings):
/// every one a built-in style sets.
fn style_names(class: ClassName) -> Vec<&'static str> {
    let kind = (class == ClassName::PlanOpening).then_some(OpeningKind::Window);
    let mut names: Vec<&'static str> = Vec::new();
    for style in STYLES {
        for (name, _) in style.settings_for(class, kind) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The classes a style sets.
const STYLE_CLASSES: [ClassName; 5] = [
    ClassName::FloorPlan,
    ClassName::PlanRoof,
    ClassName::PlanOpening,
    ClassName::PlanRoom,
    ClassName::PlanPorch,
];

/// Whether `id` is a window.
fn is_window(world: &World, id: InstanceId) -> bool {
    world.get(id).is_some_and(|i| {
        i.class() == ClassName::PlanOpening
            && matches!(i.property("Kind"), Some(Value::EnumItem(EnumItem { item, .. })) if item == "Window")
    })
}

/// What a preset of `kind` keeps from `id` (for a style, the building
/// `id` is the ground floor plan of).
pub(super) fn capture(
    world: &World,
    id: InstanceId,
    kind: SavedKind,
) -> Vec<(ClassName, Vec<(&'static str, Value)>)> {
    let read = |id: InstanceId, names: &[&'static str]| -> Vec<(&'static str, Value)> {
        let Some(instance) = world.get(id) else {
            return Vec::new();
        };
        names
            .iter()
            .filter_map(|&name| {
                let value = instance.property(name)?;
                (!matches!(value, Value::Instance(_))).then(|| (name, value.clone()))
            })
            .collect()
    };
    match kind {
        SavedKind::Style => {
            let first = |class: ClassName| {
                std::iter::once(id).chain(world.descendants(id)).find(|&d| {
                    world.get(d).map(|i| i.class()) == Some(class)
                        && (class != ClassName::PlanOpening || is_window(world, d))
                })
            };
            STYLE_CLASSES
                .into_iter()
                .filter_map(|class| {
                    let values = read(first(class)?, &style_names(class));
                    (!values.is_empty()).then_some((class, values))
                })
                .collect()
        }
        _ => {
            let Some(class) = world.get(id).map(|i| i.class()) else {
                return Vec::new();
            };
            let names: Vec<&'static str> = class
                .default_properties()
                .into_iter()
                .map(|(name, _)| name)
                .filter(|name| !placement(class, name))
                .collect();
            vec![(class, read(id, &names))]
        }
    }
}

/// The JSON a preset is saved as.
pub(super) fn preset_json(
    name: &str,
    kind: SavedKind,
    values: &[(ClassName, Vec<(&'static str, Value)>)],
) -> String {
    let mut classes = Map::new();
    for (class, list) in values {
        let mut properties = Map::new();
        for (property, value) in list {
            let text = axcenity_project::value_json(value);
            if let Ok(json) = serde_json::from_str::<Json>(&text) {
                properties.insert((*property).to_owned(), json);
            }
        }
        classes.insert(class.as_str().to_owned(), Json::Object(properties));
    }
    let mut root = Map::new();
    root.insert("format".to_owned(), Json::from(FORMAT));
    root.insert("kind".to_owned(), Json::from(kind.name()));
    root.insert("name".to_owned(), Json::from(name));
    root.insert("values".to_owned(), Json::Object(classes));
    let mut text = serde_json::to_string_pretty(&Json::Object(root)).unwrap_or_default();
    text.push('\n');
    text
}

/// A preset read back from `text`, or why it can't be. Properties a class
/// no longer has, and placement, are dropped.
pub(super) fn parse_preset(text: &str, file: &Path) -> Result<SavedPreset, String> {
    let json: Json = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let format = json.get("format").and_then(Json::as_u64).unwrap_or(0);
    if format == 0 || format > FORMAT {
        return Err(format!("format {format} isn't one this editor reads"));
    }
    let kind = json
        .get("kind")
        .and_then(Json::as_str)
        .and_then(SavedKind::of_name)
        .ok_or("no kind it knows")?;
    let name = json
        .get("name")
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .ok_or("no name")?
        .to_owned();
    let mut values = Vec::new();
    if let Some(Json::Object(classes)) = json.get("values") {
        for (class_name, properties) in classes {
            let Some(class) = ClassName::from_name(class_name) else {
                continue;
            };
            let mut list = Vec::new();
            for (property, default) in class.default_properties() {
                if placement(class, property) || matches!(default, Value::Instance(_)) {
                    continue;
                }
                let Some(json) = properties.get(property) else {
                    continue;
                };
                if let Ok(value) = axcenity_project::json_to_value(json, default.kind()) {
                    list.push((property, value));
                }
            }
            if !list.is_empty() {
                values.push((class, list));
            }
        }
    }
    Ok(SavedPreset {
        name,
        kind,
        values,
        file: file.to_owned(),
    })
}

/// `name` tidied: trimmed and cut short.
pub(super) fn tidy_name(name: &str) -> String {
    name.trim().chars().take(LONGEST_NAME).collect()
}

/// The file a preset of `kind` called `name` is saved in, in `folder` (the
/// presets folder): the kind, then the name in lower case with dashes.
pub(super) fn file_name(kind: SavedKind, name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            slug.extend(c.to_lowercase());
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "preset" } else { slug };
    format!("{}-{slug}.json", kind.name().to_lowercase())
}

/// Every preset in `folder`, by kind then name; files that can't be read
/// are skipped.
pub(super) fn read_folder(folder: &Path) -> Vec<SavedPreset> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut presets: Vec<SavedPreset> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            parse_preset(&text, &path).ok()
        })
        .collect();
    presets.sort_by(|a, b| {
        let place = |kind: SavedKind| SavedKind::ALL.iter().position(|&k| k == kind);
        place(a.kind)
            .cmp(&place(b.kind))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    presets
}

/// The presets the panel shows, read again when the folder changes, and
/// the tools' picks for new doors, windows, openings and stairs.
#[derive(Default)]
pub(in crate::app) struct PlanPresets {
    read_from: Option<(PathBuf, Option<SystemTime>)>,
    list: Vec<SavedPreset>,
    /// Per tool (Door, Window, Opening, Stairs): the file of the preset
    /// it builds new ones as, instead of its built-in one.
    for_new: [Option<PathBuf>; 4],
}

impl PlanPresets {
    /// Reads `folder` (a project's, None without one) again when it is
    /// another or its files have changed.
    fn refresh(&mut self, project: Option<&Path>) {
        let Some(project) = project else {
            self.read_from = None;
            self.list.clear();
            return;
        };
        let folder = project.join(FOLDER);
        let stamp = std::fs::metadata(&folder).and_then(|m| m.modified()).ok();
        let now = Some((folder.clone(), stamp));
        if self.read_from != now {
            self.list = read_folder(&folder);
            self.read_from = now;
        }
    }

    /// Reads the folder on the next refresh, whatever its time says.
    fn forget(&mut self) {
        self.read_from = None;
    }

    /// The presets of `kind`.
    pub(super) fn of_kind(&self, kind: SavedKind) -> impl Iterator<Item = &SavedPreset> {
        self.list.iter().filter(move |p| p.kind == kind)
    }

    fn find(&self, file: &Path) -> Option<&SavedPreset> {
        self.list.iter().find(|p| p.file == file)
    }

    /// The preset `kind`'s tool builds new ones as, if one of these.
    pub(super) fn picked_for_new(&self, kind: SavedKind) -> Option<&SavedPreset> {
        let file = self.for_new[kind.slot()?].as_deref()?;
        self.find(file).filter(|p| p.kind == kind)
    }

    /// What a new `kind` from its tool gets on top of the tool's own
    /// settings: the picked preset's values, or none.
    pub(in crate::app) fn for_new(&self, kind: SavedKind) -> Vec<(&'static str, Value)> {
        self.picked_for_new(kind)
            .map(|p| p.values_for(class_of(kind)).to_vec())
            .unwrap_or_default()
    }

    /// Builds new `kind`s as `file`'s preset, or (None) as the tool's own.
    pub(in crate::app) fn pick_for_new(&mut self, kind: SavedKind, file: Option<PathBuf>) {
        if let Some(slot) = kind.slot() {
            self.for_new[slot] = file;
        }
    }
}

/// The class a preset of `kind` sets (a style's first).
fn class_of(kind: SavedKind) -> ClassName {
    match kind {
        SavedKind::Door | SavedKind::Window | SavedKind::Opening => ClassName::PlanOpening,
        SavedKind::Stairs => ClassName::PlanStair,
        SavedKind::Style => ClassName::FloorPlan,
    }
}

/// What a click in the panel's preset rows asked for.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum SavedAsk {
    /// Keep `from` (or, for a style, the building it is in) as a preset.
    Save {
        kind: SavedKind,
        from: InstanceId,
        name: String,
    },
    /// Build `ids` (a style: the building of the first) as the preset.
    Apply {
        file: PathBuf,
        ids: Vec<InstanceId>,
    },
    /// New ones from the tool are built as this preset (None: the tool's
    /// own).
    ForNew {
        kind: SavedKind,
        file: Option<PathBuf>,
    },
    Delete(PathBuf),
}

/// The editor's id for the name being typed into Save as Preset.
fn name_id(kind: SavedKind) -> egui::Id {
    egui::Id::new(("plan_preset_name", kind.name()))
}

/// A saved preset's card: the same picture a built-in one of its kind
/// has, under its name.
fn saved_card(ui: &mut egui::Ui, on: bool, preset: &SavedPreset) -> egui::Response {
    let size = option_pictures::PICTURE;
    let width = option_pictures::CARD_WIDTH;
    match preset.kind {
        SavedKind::Stairs => {
            let (shape, left) = preset.stair_picture();
            option_pictures::card(ui, on, &preset.name, size, width, |p, r, accent| {
                option_pictures::draw_stairs(p, r, accent, shape, left);
            })
        }
        SavedKind::Style => {
            let shape = preset.roof_picture();
            option_pictures::card(ui, on, &preset.name, size, width, |p, r, _| {
                option_pictures::draw_roof(p, r, shape);
            })
        }
        _ => {
            let picture = preset.opening_picture();
            option_pictures::card(ui, on, &preset.name, size, width, |p, r, _| {
                if let Some(picture) = &picture {
                    option_pictures::draw_preset(p, r, picture);
                }
            })
        }
    }
}

/// Where a preset row is drawn: the presets, the world they'd change, and
/// whether there's a project folder to save one in.
pub(super) struct Row<'a> {
    pub presets: &'a PlanPresets,
    pub world: &'a World,
    pub has_project: bool,
}

/// The row of your own presets of `kind` and Save as Preset, under the
/// built-in ones. `apply_to` are what a click builds (none: the tool's
/// next ones); `save_from` is what Save as Preset keeps.
pub(super) fn saved_presets_row(
    ui: &mut egui::Ui,
    row: Row<'_>,
    kind: SavedKind,
    apply_to: &[InstanceId],
    save_from: Option<InstanceId>,
    ask: &mut Option<SavedAsk>,
) {
    let presets: Vec<&SavedPreset> = row.presets.of_kind(kind).collect();
    let for_new = apply_to.is_empty();
    let picked = row.presets.picked_for_new(kind).map(|p| &p.file);
    let weak = theme::palette(ui.ctx()).text_weak;
    if presets.is_empty() && for_new {
        ui.label(
            egui::RichText::new(format!(
                "Select {} and use Save as Preset to keep your own here.",
                match kind {
                    // Stairs are many, not "a stairs".
                    SavedKind::Stairs => "stairs".to_owned(),
                    _ => format!("a {}", kind.name().to_lowercase()),
                }
            ))
            .color(weak),
        );
    } else if !presets.is_empty() && kind != SavedKind::Style {
        ui.label(egui::RichText::new("Your presets").color(weak));
    }
    ui.horizontal_wrapped(|ui| {
            for preset in &presets {
                let on = if for_new {
                    picked == Some(&preset.file)
                } else {
                    !apply_to.is_empty() && preset_edits(row.world, preset, apply_to).is_empty()
                };
                let tip = if for_new {
                    "Your preset: new ones from this tool are built this way. Right-click to delete it."
                } else if kind == SavedKind::Style {
                    "Your style: give the whole building this look in one step. Right-click to delete it."
                } else {
                    "Your preset: build the selection this way. Right-click to delete it."
                };
                let card = saved_card(ui, on, preset).tip(tip);
                if card.clicked() {
                    *ask = Some(if for_new {
                        SavedAsk::ForNew {
                            kind,
                            file: (!on).then(|| preset.file.clone()),
                        }
                    } else {
                        SavedAsk::Apply {
                            file: preset.file.clone(),
                            ids: apply_to.to_vec(),
                        }
                    });
                }
                card.context_menu(|ui| {
                    if ui
                        .button(theme::with_icon(icons::TRASH, "Delete Preset"))
                        .clicked()
                    {
                        *ask = Some(SavedAsk::Delete(preset.file.clone()));
                        ui.close();
                    }
                });
            }
        });
    let Some(from) = save_from else {
        return;
    };
    let has_project = row.has_project;
    let label = if kind == SavedKind::Style {
        "Save Style…"
    } else {
        "Save as Preset…"
    };
    let button = ui
            .add_enabled(
                has_project,
                egui::Button::new(theme::with_icon(icons::FLOPPY_DISK, label)),
            )
            .tip(if has_project {
                "Keep how this is built under a name, as a card here, to build others the same way. It's saved in the project's presets folder."
            } else {
                "Save the project first: presets are kept in its folder."
            });
    egui::Popup::menu(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let id = name_id(kind);
            let mut name: String = ui
                .data_mut(|d| d.get_temp(id))
                .unwrap_or_else(|| format!("My {}", kind.name()));
            ui.label("Name");
            let field = ui.add(
                egui::TextEdit::singleline(&mut name)
                    .desired_width(180.0)
                    .char_limit(LONGEST_NAME),
            );
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let name = tidy_name(&name);
            let same = presets.iter().any(|p| p.name.eq_ignore_ascii_case(&name));
            if same {
                ui.label(
                    egui::RichText::new("Replaces the preset of that name.")
                        .color(theme::palette(ui.ctx()).text_weak),
                );
            }
            let save = ui
                .add_enabled(!name.is_empty(), egui::Button::new("Save"))
                .clicked();
            if (save || entered) && !name.is_empty() {
                *ask = Some(SavedAsk::Save {
                    kind,
                    from,
                    name: name.clone(),
                });
                ui.data_mut(|d| d.remove::<String>(id));
                ui.close();
            } else {
                ui.data_mut(|d| d.insert_temp(id, name));
            }
        });
}

/// The changes that build `ids` as `preset`, per Instance: only values that
/// differ. A style's are on its building (the first id's), with window
/// values on windows only.
pub(super) fn preset_edits(
    world: &World,
    preset: &SavedPreset,
    ids: &[InstanceId],
) -> Vec<(InstanceId, Vec<Edit>)> {
    let targets: Vec<InstanceId> = match preset.kind {
        SavedKind::Style => {
            let Some(&first) = ids.first() else {
                return Vec::new();
            };
            let root = super::style_pictures::root_of(world, first);
            std::iter::once(root)
                .chain(world.descendants(root))
                .collect()
        }
        _ => ids.to_vec(),
    };
    let mut edits = Vec::new();
    for id in targets {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let class = instance.class();
        let fits = match preset.kind {
            SavedKind::Style => class != ClassName::PlanOpening || is_window(world, id),
            kind => class == class_of(kind),
        };
        if !fits {
            continue;
        }
        let list: Vec<Edit> = preset
            .values_for(class)
            .iter()
            .filter(|(name, value)| instance.property(name) != Some(value))
            .map(|(name, value)| Edit::Property(name, value.clone()))
            .collect();
        if !list.is_empty() {
            edits.push((id, list));
        }
    }
    edits
}

impl EditorApp {
    /// The project's floor plan presets, read again if they changed.
    pub(super) fn refresh_plan_presets(&mut self) {
        let folder = self.project.as_ref().map(|p| p.folder.clone());
        self.plan_presets.refresh(folder.as_deref());
    }

    /// Does what a preset row asked for.
    pub(super) fn do_saved_ask(&mut self, ask: SavedAsk) {
        if self.playing() {
            return;
        }
        match ask {
            SavedAsk::Save { kind, from, name } => self.save_plan_preset(kind, from, &name),
            SavedAsk::Apply { file, ids } => {
                let Some(preset) = self.plan_presets.find(&file).cloned() else {
                    return;
                };
                self.apply_plan_preset(&preset, &ids);
            }
            SavedAsk::ForNew { kind, file } => self.plan_presets.pick_for_new(kind, file),
            SavedAsk::Delete(file) => {
                match std::fs::remove_file(&file) {
                    Ok(()) => self.output.info(format!(
                        "Deleted the preset {}.",
                        file.file_name()
                            .map_or(String::new(), |n| n.to_string_lossy().into_owned())
                    )),
                    Err(err) => self
                        .output
                        .error(format!("Couldn't delete the preset: {err}")),
                }
                self.plan_presets.forget();
                self.refresh_plan_presets();
            }
        }
    }

    /// Keeps `from` as a preset of `kind` called `name`, in the project's
    /// presets folder (replacing one of that name). It's what the tool
    /// builds new ones as from then on.
    pub(super) fn save_plan_preset(&mut self, kind: SavedKind, from: InstanceId, name: &str) {
        let Some(project) = self.project.as_ref().map(|p| p.folder.clone()) else {
            self.output
                .error("Save the project first: presets are kept in its folder.");
            return;
        };
        let name = tidy_name(name);
        if name.is_empty() {
            return;
        }
        let from = match kind {
            SavedKind::Style => super::style_pictures::root_of(&self.world, from),
            _ => from,
        };
        let values = capture(&self.world, from, kind);
        if values.iter().all(|(_, list)| list.is_empty()) {
            return;
        }
        let folder = project.join(FOLDER);
        // A preset of the same name and kind is replaced, whatever its
        // file is called.
        let file = self
            .plan_presets
            .of_kind(kind)
            .find(|p| p.name.eq_ignore_ascii_case(&name))
            .map(|p| p.file.clone())
            .unwrap_or_else(|| folder.join(file_name(kind, &name)));
        let text = preset_json(&name, kind, &values);
        let written = std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&file, text));
        match written {
            Ok(()) => {
                self.output.info(format!(
                    "Saved the {} preset \"{name}\".",
                    kind.name().to_lowercase()
                ));
                self.plan_presets.forget();
                self.refresh_plan_presets();
                if kind != SavedKind::Style {
                    self.plan_presets.pick_for_new(kind, Some(file));
                }
            }
            Err(err) => self
                .output
                .error(format!("Couldn't save the preset: {err}")),
        }
    }

    /// Builds `ids` as `preset` (a style: the whole building of the
    /// first), as one undo step.
    pub(super) fn apply_plan_preset(&mut self, preset: &SavedPreset, ids: &[InstanceId]) {
        let edits = preset_edits(&self.world, preset, ids);
        let Some(&(first, _)) = edits.first() else {
            return;
        };
        let who = match preset.kind {
            SavedKind::Style => {
                let root = super::style_pictures::root_of(&self.world, ids[0]);
                self.world
                    .get(root)
                    .map_or(String::new(), |i| i.name().to_owned())
            }
            _ if edits.len() == 1 => self
                .world
                .get(first)
                .map_or(String::new(), |i| i.name().to_owned()),
            kind => format!("{} {}", edits.len(), plural(kind)),
        };
        let (key, label) = match preset.kind {
            SavedKind::Style => ("WallMaterial", format!("Style {who} {}", preset.name)),
            SavedKind::Stairs => ("Shape", format!("Make {who} {}", preset.name)),
            _ => ("Kind", format!("Make {who} {}", preset.name)),
        };
        self.change_many(Field::Property(key), label, edits);
        self.generate_frame();
    }
}

fn plural(kind: SavedKind) -> &'static str {
    match kind {
        SavedKind::Door => "Doors",
        SavedKind::Window => "Windows",
        SavedKind::Opening => "Openings",
        SavedKind::Stairs => "Stairs",
        SavedKind::Style => "Buildings",
    }
}
