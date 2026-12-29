//! The Debris Studio tab: one rock's or piece of wood's recipe
//! (`.axdebris`, `procedural::debris`) with a live preview. Kept small on
//! purpose (Paul found the Tree Studio's many sliders overwhelming): the
//! kind and the environment are cards, and a handful of settings, each
//! with an icon, a line on what it does and words for its two ends.
//!
//! Each edit makes the piece again on another thread and writes it into
//! the project at once (recipe, model and maps; there's nothing to save),
//! and the app hands the model to `Assets` under its `.glb`, so every
//! copy in the scene changes with it. Edits have their own undo while the
//! tab is in use: dragging a slider is one step, made once it's let go.

use std::sync::mpsc;

use axcenity_editor_kit::numeric;
use axcenity_editor_tools::object_viewer::ObjectViewer;
use axcenity_locale::{tr, tr_args, tr_key};
use axcenity_procedural::debris::{DebrisRecipe, Detail, Environment, Kind};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use crate::color_palette;
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets::{self, Role, Tip};

/// Below this width the preview goes under the settings.
const STACK_BELOW: f32 = 600.0;
/// The preview's height when it's under the settings.
const STACKED_PREVIEW_HEIGHT: f32 = 240.0;

/// A piece made from a recipe, ready for `Assets`.
pub struct Made {
    pub model: axcenity_assets::Model,
    pub stats: MadeStats,
}

/// What the readout says about the piece shown.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeStats {
    /// Triangles of each copy, the full one first.
    pub triangles: Vec<usize>,
    /// The maps' size in texels.
    pub texture: (u32, u32),
    /// Length, height and width in units.
    pub size: [f32; 3],
    pub seconds: f32,
}

/// The recipe open in the tab.
#[derive(Clone, Debug)]
pub struct DebrisDocument {
    /// Its file stem: `assets/debris/<stem>.axdebris`.
    pub stem: String,
    pub recipe: DebrisRecipe,
    undo: Vec<DebrisRecipe>,
    redo: Vec<DebrisRecipe>,
}

impl DebrisDocument {
    pub fn new(stem: String, recipe: DebrisRecipe) -> Self {
        Self {
            stem,
            recipe,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn mesh_id(&self) -> String {
        format!("{}/{}.glb", crate::app::debris::DEBRIS_FOLDER, self.stem)
    }
}

/// What the tab asks the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum DebrisAction {
    /// Open the recipe of `kind` in `environment` (made if missing).
    Open(Kind, Environment),
    /// Open the project's recipe `assets/debris/<stem>.axdebris`.
    OpenStem(String),
    /// Insert the open piece in front of the camera.
    Insert,
    /// Close the recipe and show the picker.
    Close,
}

#[derive(Default)]
pub struct DebrisStudio {
    pub document: Option<DebrisDocument>,
    /// The preview: the piece alone.
    pub viewer: ObjectViewer,
    /// The piece being made, and the recipe it's made from.
    job: Option<(DebrisRecipe, mpsc::Receiver<Result<Made, String>>)>,
    /// The recipe the preview shows.
    shown: Option<DebrisRecipe>,
    pub stats: Option<MadeStats>,
    pub error: Option<String>,
    /// The size of the model the scene's copies were sized for: the last
    /// one made, else the one loaded when the first edit started. The
    /// copies are resized by how much the next one differs.
    pub model_size: Option<[f32; 3]>,
    edit_start: Option<DebrisRecipe>,
    dragging: bool,
    hovered: bool,
    /// The environment the picker makes new pieces for.
    pub environment: Environment,
    /// The project's recipes, for the picker: (stem, title).
    pub recipes: Vec<(String, String)>,
}

impl DebrisStudio {
    pub fn has_pointer(&self) -> bool {
        self.hovered
    }

    /// Opens `document` in place of the one open.
    pub fn open(&mut self, document: DebrisDocument) {
        self.environment = document.recipe.environment;
        self.document = Some(document);
        self.job = None;
        self.shown = None;
        self.model_size = None;
        self.stats = None;
        self.error = None;
        self.edit_start = None;
    }

    /// Shows the picker.
    pub fn close(&mut self) {
        self.document = None;
        self.job = None;
        self.shown = None;
        self.model_size = None;
        self.stats = None;
        self.error = None;
        self.edit_start = None;
    }

    pub fn steps(&self) -> (usize, usize) {
        self.document
            .as_ref()
            .map_or((0, 0), |doc| (doc.undo.len(), doc.redo.len()))
    }

    pub fn undo(&mut self) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        let Some(before) = document.undo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut document.recipe, before);
        document.redo.push(now);
        self.edit_start = None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(document) = &mut self.document else {
            return false;
        };
        let Some(after) = document.redo.pop() else {
            return false;
        };
        let now = std::mem::replace(&mut document.recipe, after);
        document.undo.push(now);
        self.edit_start = None;
        true
    }

    /// An edit made outside the sliders (New seed, Reset) as one undo step.
    pub fn edit(&mut self, change: impl FnOnce(&mut DebrisRecipe)) {
        let Some(document) = &mut self.document else {
            return;
        };
        let before = document.recipe.clone();
        change(&mut document.recipe);
        document.recipe = document.recipe.clone().clamped();
        if document.recipe != before {
            document.undo.push(before);
            document.redo.clear();
        }
    }

    /// The open recipe, when it should be made again: it differs from
    /// what's shown, nothing is being made and no slider is held.
    pub fn needs_making(&self) -> Option<&DebrisRecipe> {
        let recipe = &self.document.as_ref()?.recipe;
        (self.shown.as_ref() != Some(recipe) && self.job.is_none() && !self.dragging)
            .then_some(recipe)
    }

    /// Starts making `recipe`, the work done by `make` on another thread.
    pub fn start_making(
        &mut self,
        recipe: DebrisRecipe,
        make: impl FnOnce(&DebrisRecipe) -> Result<Made, String> + Send + 'static,
    ) {
        let (send, receive) = mpsc::channel();
        let job_recipe = recipe.clone();
        std::thread::Builder::new()
            .name("debris studio".to_owned())
            .spawn(move || {
                let _ = send.send(make(&job_recipe));
            })
            .expect("a thread starts");
        self.job = Some((recipe, receive));
    }

    /// The piece made since last asked, if one is.
    pub fn take_made(&mut self) -> Option<Result<Made, String>> {
        let (_, receive) = self.job.as_ref()?;
        let result = match receive.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err("making it stopped".to_owned()),
        };
        let (recipe, _) = self.job.take()?;
        self.shown = Some(recipe);
        Some(result)
    }

    /// Waits for the piece being made (tests).
    #[cfg(test)]
    pub fn wait(&mut self) -> Option<Result<Made, String>> {
        let (recipe, receive) = self.job.take()?;
        let result = receive
            .recv()
            .unwrap_or_else(|_| Err("making it stopped".to_owned()));
        self.shown = Some(recipe);
        Some(result)
    }

    pub fn making(&self) -> bool {
        self.job.is_some()
    }

    /// Draws the tab. Returns what the app should do.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &axcenity_assets::Assets,
    ) -> Option<DebrisAction> {
        self.hovered = ui.rect_contains_pointer(ui.max_rect());
        let mut action = None;
        if self.document.is_none() {
            egui::ScrollArea::vertical()
                .id_salt("debris studio picker")
                .auto_shrink([false, false])
                .show(ui, |ui| self.picker(ui, &mut action));
            return action;
        }
        self.toolbar(ui, &mut action);
        let before = self.document.as_ref().map(|d| d.recipe.clone());
        responsive::split(ui, STACK_BELOW, 0.45, |ui, pane| match pane {
            0 => {
                egui::ScrollArea::vertical()
                    .id_salt("debris studio settings")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.settings(ui, &mut action));
            }
            _ => {
                if ui.available_width() < STACK_BELOW {
                    ui.set_max_height(STACKED_PREVIEW_HEIGHT);
                }
                self.preview(ui, render_state, assets);
            }
        });
        self.note_edit(ui, before);
        action
    }

    /// One undo step per edit: the recipe before it is kept until the
    /// pointer is let go and nothing is being typed.
    fn note_edit(&mut self, ui: &egui::Ui, before: Option<DebrisRecipe>) {
        let Some(document) = &mut self.document else {
            return;
        };
        if let Some(before) = before
            && document.recipe != before
            && self.edit_start.is_none()
        {
            self.edit_start = Some(before);
            document.redo.clear();
        }
        let held = ui.input(|input| input.pointer.any_down());
        let was_dragging = self.dragging;
        self.dragging = held && self.edit_start.is_some();
        if was_dragging && !self.dragging {
            ui.ctx().request_repaint();
        }
        let busy = held || ui.ctx().memory(|memory| memory.focused().is_some());
        if !busy
            && let Some(start) = self.edit_start.take()
            && start != document.recipe
        {
            document.undo.push(start);
        }
    }

    /// With nothing open: the environment, then a card for each kind, then
    /// the project's own pieces.
    fn picker(&mut self, ui: &mut egui::Ui, action: &mut Option<DebrisAction>) {
        let palette = theme::palette(ui.ctx());
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new(tr("Pick a rock or piece of wood to shape"))
                .size(theme::type_scale::TITLE)
                .color(palette.text_strong),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(tr(
                    "Choose where it lies, then a kind. Every change is saved into the \
                     project at once, and every copy in the scene changes with it.",
                ))
                .color(palette.text_weak),
            )
            .wrap(),
        );
        ui.add_space(8.0);
        widgets::section_label(ui, tr("Where it lies"));
        environment_cards(ui, &mut self.environment);
        ui.add_space(8.0);
        widgets::section_label(ui, tr("Kind"));
        let environment = self.environment;
        ui.horizontal_wrapped(|ui| {
            for kind in Kind::ALL {
                if kind_card(ui, kind, false).clicked() {
                    *action = Some(DebrisAction::Open(kind, environment));
                }
            }
        });
        if !self.recipes.is_empty() {
            ui.add_space(8.0);
            widgets::section_label(ui, tr("In this project"));
            ui.horizontal_wrapped(|ui| {
                for (stem, title) in &self.recipes {
                    if ui
                        .add(widgets::button(Role::Secondary, None, stem, &palette))
                        .tip(title.as_str())
                        .clicked()
                    {
                        *action = Some(DebrisAction::OpenStem(stem.clone()));
                    }
                }
            });
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, action: &mut Option<DebrisAction>) {
        let palette = theme::palette(ui.ctx());
        let Some(document) = &self.document else {
            return;
        };
        let title = document.recipe.title();
        let stem = document.stem.clone();
        let (can_undo, can_redo) = (!document.undo.is_empty(), !document.redo.is_empty());
        let kind = document.recipe.kind;
        responsive::toolbar(ui, |ui| {
            ui.label(egui::RichText::new(theme::with_icon(kind_icon(kind), &stem)).strong())
                .tip(title.as_str());
            if widgets::icon_button(ui, icons::SQUARES_FOUR, tr("Pick another piece"), false)
                .clicked()
            {
                *action = Some(DebrisAction::Close);
            }
            if widgets::icon_button(
                ui,
                icons::ARROW_COUNTER_CLOCKWISE,
                tr("Undo (Ctrl+Z)"),
                false,
            )
            .clicked()
                && can_undo
            {
                self.undo();
            }
            if widgets::icon_button(ui, icons::ARROW_CLOCKWISE, tr("Redo (Ctrl+Y)"), false)
                .clicked()
                && can_redo
            {
                self.redo();
            }
            if widgets::icon_button(
                ui,
                icons::DICE_FIVE,
                tr("New seed: another piece of the same kind and settings"),
                false,
            )
            .clicked()
            {
                self.edit(|recipe| recipe.seed = recipe.seed.wrapping_add(1));
            }
            if widgets::icon_button(
                ui,
                icons::ARROWS_COUNTER_CLOCKWISE,
                tr("Reset: the kind's own size and shape, keeping its seed"),
                false,
            )
            .clicked()
            {
                self.edit(|recipe| {
                    *recipe = DebrisRecipe {
                        seed: recipe.seed,
                        ..DebrisRecipe::new(recipe.kind, recipe.environment)
                    }
                });
            }
            if ui
                .add(widgets::button(
                    Role::Primary,
                    Some(icons::PLUS),
                    tr("Insert"),
                    &palette,
                ))
                .tip(tr("Put a copy of this piece in front of the camera."))
                .clicked()
            {
                *action = Some(DebrisAction::Insert);
            }
        });
    }

    fn preview(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &axcenity_assets::Assets,
    ) {
        let palette = theme::palette(ui.ctx());
        let readout = match (&self.error, &self.stats) {
            (Some(error), _) => error.clone(),
            (None, Some(stats)) => readout(stats),
            (None, None) => tr("Making it…").to_owned(),
        };
        let note = if self.dragging {
            tr("Let go to make it again.").to_owned()
        } else if self.making() {
            tr("Making it…").to_owned()
        } else {
            readout
        };
        ui.add(
            egui::Label::new(
                egui::RichText::new(note)
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak),
            )
            .wrap(),
        );
        if self.viewer.is_empty() {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(tr("Making it…")).color(palette.text_weak));
            });
        } else {
            self.viewer.ui(ui, render_state, assets);
        }
        if self.making() {
            ui.ctx().request_repaint();
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui, action: &mut Option<DebrisAction>) {
        let Some(document) = &mut self.document else {
            return;
        };
        let recipe = &mut document.recipe;
        widgets::section(icons::GLOBE_HEMISPHERE_WEST, tr("Where it lies"))
            .id_salt("debris environment")
            .show(ui, |ui| {
                let mut environment = recipe.environment;
                environment_cards(ui, &mut environment);
                if environment != recipe.environment {
                    // Its twin there: another file, so it's opened rather
                    // than edited (the pieces here keep their look).
                    *action = Some(DebrisAction::Open(recipe.kind, environment));
                }
            });
        widgets::section(icons::POLYGON, tr("Kind"))
            .id_salt("debris kind")
            .default_open(false)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for kind in Kind::ALL {
                        if kind_card(ui, kind, kind == recipe.kind).clicked() && kind != recipe.kind
                        {
                            *action = Some(DebrisAction::Open(kind, recipe.environment));
                        }
                    }
                });
            });
        widgets::section(icons::RULER, tr("Shape"))
            .id_salt("debris shape")
            .show(ui, |ui| shape(ui, recipe));
        widgets::section(icons::PALETTE, tr("Look"))
            .id_salt("debris look")
            .show(ui, |ui| look(ui, recipe));
        *recipe = recipe.clone().clamped();
    }
}

/// The readout under the preview: size, triangles of each copy, textures.
fn readout(stats: &MadeStats) -> String {
    let triangles: Vec<String> = stats.triangles.iter().map(|n| thousands(*n)).collect();
    tr_args(
        "{size} · {triangles} triangles (near, middle, far) · textures {width} × {height} · made in {seconds} s",
        &[
            (
                "size",
                &format!(
                    "{:.1} × {:.1} × {:.1}",
                    stats.size[0], stats.size[1], stats.size[2]
                ),
            ),
            ("triangles", &triangles.join(" / ")),
            ("width", &stats.texture.0.to_string()),
            ("height", &stats.texture.1.to_string()),
            ("seconds", &format!("{:.1}", stats.seconds)),
        ],
    )
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// The icon of a kind.
pub fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Boulder => icons::HEXAGON,
        Kind::Rock => icons::POLYGON,
        Kind::Stone => icons::OCTAGON,
        Kind::Pebble => icons::EGG,
        Kind::Slab => icons::STACK,
        Kind::Outcrop => icons::MOUNTAINS,
        Kind::Crag => icons::CUBE,
        Kind::Stick => icons::LINE_SEGMENT,
        Kind::Branch => icons::LINE_SEGMENTS,
        Kind::Log => icons::CIRCLES_THREE,
        Kind::Stump => icons::TREE_EVERGREEN,
    }
}

/// The icon of an environment.
pub fn environment_icon(environment: Environment) -> &'static str {
    match environment {
        Environment::Forest => icons::TREE,
        Environment::Desert => icons::CACTUS,
        Environment::Snow => icons::SNOWFLAKE,
        Environment::Riverbed => icons::WAVES,
        Environment::Mountain => icons::MOUNTAINS,
        Environment::Volcanic => icons::FLAME,
    }
}

/// A chip for each environment, its look on hover.
fn environment_cards(ui: &mut egui::Ui, environment: &mut Environment) {
    ui.horizontal_wrapped(|ui| {
        for env in Environment::ALL {
            let label = theme::with_icon(environment_icon(env), tr(env.name()));
            if widgets::chip(ui, &label, env == *environment)
                .tip(tr(env.description()))
                .clicked()
            {
                *environment = env;
            }
        }
    });
}

/// A card for a kind: its icon, name and size, what it is on hover.
fn kind_card(ui: &mut egui::Ui, kind: Kind, selected: bool) -> egui::Response {
    let label = theme::with_icon(kind_icon(kind), tr(kind.name()));
    widgets::chip(ui, &label, selected).tip(format!(
        "{} {}",
        tr(kind.description()),
        tr_args(
            "About {size} units across.",
            &[("size", &format!("{}", kind.default_size()))]
        )
    ))
}

/// One setting's row: its icon and name, a slider, and the words for its
/// two ends under it.
struct Setting<'a> {
    icon: &'a str,
    name: &'a str,
    ends: (&'a str, &'a str),
    hint: &'a str,
}

impl Setting<'_> {
    fn row(&self, ui: &mut egui::Ui, slider: impl FnOnce(&mut egui::Ui) -> egui::Response) {
        let palette = theme::palette(ui.ctx());
        ui.add(
            egui::Label::new(
                egui::RichText::new(theme::with_icon(self.icon, tr(self.name)))
                    .color(palette.text_secondary),
            )
            .extend(),
        )
        .tip(tr(self.hint));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            slider(ui).tip(tr(self.hint));
            let (low, high) = self.ends;
            let small = |text: &str| {
                egui::RichText::new(text.to_owned())
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak)
            };
            let width = ui.spacing().slider_width;
            ui.allocate_ui_with_layout(
                egui::vec2(width, theme::type_scale::SMALL + 2.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    ui.label(small(tr(low)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(small(tr(high)));
                    });
                },
            );
        });
        ui.end_row();
    }

    /// A share from 0 to 1, shown as a percentage.
    fn share(&self, ui: &mut egui::Ui, value: &mut f32, max: f32) {
        let mut percent = *value / max * 100.0;
        let mut changed = false;
        self.row(ui, |ui| {
            let response = numeric::slider(ui, self.name, &mut percent, 0.0..=100.0, "%");
            changed = response.changed();
            response
        });
        if changed {
            *value = percent / 100.0 * max;
        }
    }
}

/// Sliders as wide as the panel lets them.
fn widen(ui: &mut egui::Ui) {
    let wide = responsive::form_slider_width(ui.available_width());
    if wide > ui.spacing().slider_width {
        ui.spacing_mut().slider_width = wide;
    }
}

/// Size and the kind's own shape settings: a rock's proportions and
/// surface, a stick's thickness, bend and side limbs.
fn shape(ui: &mut egui::Ui, recipe: &mut DebrisRecipe) {
    widen(ui);
    let (low, high) = recipe.kind.size_range();
    let wood = recipe.kind.is_wood();
    responsive::form(ui, "debris shape form", |ui| {
        Setting {
            icon: icons::RULER,
            name: tr_key("Size"),
            ends: (tr_key("Small"), tr_key("Large")),
            hint: tr_key("Its longest side, in units (1 unit is 0.35 m)."),
        }
        .row(ui, |ui| {
            numeric::scrub_with(
                ui,
                "recipe.size",
                &mut recipe.size,
                &numeric::Scrub {
                    range: [low, high],
                    unit: "units",
                    default: None,
                    scale: numeric::Scale::Log,
                },
            )
        });
        let s = &mut recipe.shape;
        if wood {
            Setting {
                icon: icons::CIRCLE,
                name: tr_key("Thickness"),
                ends: (tr_key("Thin"), tr_key("Thick")),
                hint: tr_key("How thick it is for its kind."),
            }
            .share(ui, &mut s.thickness, 1.0);
            Setting {
                icon: icons::SPIRAL,
                name: tr_key("Bend"),
                ends: (tr_key("Straight"), tr_key("Crooked")),
                hint: tr_key("How much it bends and wanders along its length."),
            }
            .share(ui, &mut s.bend, 1.0);
            let (name, hint, low) = if recipe.kind == Kind::Stump {
                (
                    tr_key("Roots"),
                    tr_key("How many roots spread from its foot over the ground."),
                    tr_key("Few"),
                )
            } else {
                (
                    tr_key("Side limbs"),
                    tr_key("A branch's side limbs, a stick's twigs, a log's stubs."),
                    tr_key("None"),
                )
            };
            Setting {
                icon: icons::LINE_SEGMENTS,
                name,
                ends: (low, tr_key("Many")),
                hint,
            }
            .row(ui, |ui| {
                numeric::slider(ui, "s.forks", &mut s.forks, 0..=8, "")
            });
            if recipe.kind == Kind::Stump {
                Setting {
                    icon: icons::ARROWS_VERTICAL,
                    name: tr_key("Height"),
                    ends: (tr_key("On a mound"), tr_key("Tall")),
                    hint: tr_key(
                        "How tall its trunk stands. A low stump has grown over a mound or a boulder, its roots arching down over it: put a rock under it.",
                    ),
                }
                .row(ui, |ui| {
                    numeric::slider(ui, "s.height", &mut s.height, 0.1..=2.0, "")
                });
            }
        } else {
            Setting {
                icon: icons::ARROWS_HORIZONTAL,
                name: tr_key("Length"),
                ends: (tr_key("Round"), tr_key("Long")),
                hint: tr_key("How much longer it is than wide."),
            }
            .row(ui, |ui| {
                numeric::slider(ui, "s.length", &mut s.length, 1.0..=4.0, "")
            });
            Setting {
                icon: icons::ARROWS_VERTICAL,
                name: tr_key("Height"),
                ends: (tr_key("Flat"), tr_key("Tall")),
                hint: tr_key("How tall it is for its width."),
            }
            .row(ui, |ui| {
                numeric::slider(ui, "s.height", &mut s.height, 0.1..=2.0, "")
            });
            Setting {
                icon: icons::DIAMOND,
                name: tr_key("Sharpness"),
                ends: (tr_key("Worn smooth"), tr_key("Freshly broken")),
                hint: tr_key("Rounded by weather and water, or sharp with flat broken faces."),
            }
            .share(ui, &mut s.sharpness, 1.0);
            Setting {
                icon: icons::WAVE_SINE,
                name: tr_key("Roughness"),
                ends: (tr_key("Smooth"), tr_key("Bumpy")),
                hint: tr_key("How bumpy its surface is."),
            }
            .share(ui, &mut s.roughness, 1.0);
        }
    });
    if !wood {
        let palette = theme::palette(ui.ctx());
        egui::CollapsingHeader::new(
            egui::RichText::new(tr("More"))
                .size(theme::type_scale::SMALL)
                .color(palette.text_weak),
        )
        .id_salt("debris shape more")
        .default_open(false)
        .show(ui, |ui| {
            responsive::form(ui, "debris shape more form", |ui| {
                let s = &mut recipe.shape;
                Setting {
                    icon: icons::LIGHTNING,
                    name: tr_key("Cracks"),
                    ends: (tr_key("None"), tr_key("Deep")),
                    hint: tr_key("How many and how deep its cracks are."),
                }
                .share(ui, &mut s.cracks, 1.0);
                Setting {
                    icon: icons::STACK,
                    name: tr_key("Layers"),
                    ends: (tr_key("None"), tr_key("Strong")),
                    hint: tr_key(
                        "Ledges of rock laid down in layers, as sandstone and slate have.",
                    ),
                }
                .share(ui, &mut s.layers, 1.0);
                Setting {
                    icon: icons::ARROW_LINE_DOWN,
                    name: tr_key("Sunk in"),
                    ends: (tr_key("On top"), tr_key("Half buried")),
                    hint: tr_key(
                        "How much of it is cut flat underneath, as if sunk into the ground.",
                    ),
                }
                .share(ui, &mut s.buried, 0.5);
            });
        });
    }
}

/// What settles on it, its tint and its detail.
fn look(ui: &mut egui::Ui, recipe: &mut DebrisRecipe) {
    widen(ui);
    let cover_name = match recipe.environment {
        Environment::Forest | Environment::Riverbed => tr_key("Moss"),
        Environment::Desert => tr_key("Sand"),
        Environment::Snow => tr_key("Snow"),
        Environment::Mountain => tr_key("Lichen"),
        Environment::Volcanic => tr_key("Ash"),
    };
    responsive::form(ui, "debris look form", |ui| {
        Setting {
            icon: icons::DROP,
            name: cover_name,
            ends: (tr_key("None"), tr_key("Covered")),
            hint: tr_key("How much moss, sand, snow, lichen or ash settles on it; the middle is the environment's usual amount."),
        }
        .share(ui, &mut recipe.cover, 1.0);
        let palette = theme::palette(ui.ctx());
        ui.add(
            egui::Label::new(
                egui::RichText::new(theme::with_icon(icons::PAINT_BUCKET, tr("Tint")))
                    .color(palette.text_secondary),
            )
            .extend(),
        )
        .tip(tr("Multiplies its color. White leaves it as photographed."));
        let mut srgb = recipe
            .tint
            .map(|c| egui::ecolor::gamma_u8_from_linear_f32(c.min(1.0)));
        if color_palette::edit_srgb(ui, &mut srgb)
            .tip(tr("Multiplies its color. White leaves it as photographed."))
            .changed()
        {
            recipe.tint = srgb.map(egui::ecolor::linear_f32_from_gamma_u8);
        }
        ui.end_row();
        ui.add(
            egui::Label::new(
                egui::RichText::new(theme::with_icon(icons::GAUGE, tr("Detail")))
                    .color(palette.text_secondary),
            )
            .extend(),
        )
        .tip(tr(
            "How fine its shape and textures are. Simpler copies for far away are always made, \
             and High and Cinematic rocks draw as virtualized geometry, so they cost little in \
             the distance.",
        ));
        ui.horizontal_wrapped(|ui| {
            for detail in Detail::ALL {
                if widgets::chip(ui, tr(detail.name()), detail == recipe.detail).clicked() {
                    recipe.detail = detail;
                }
            }
        });
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tab_draws_its_picker_and_settings_in_a_narrow_column() {
        let ctx = theme::test_context();
        let assets = axcenity_assets::Assets::new(std::env::temp_dir());
        for document in [
            None,
            Some(DebrisDocument::new(
                "ForestBoulder".into(),
                DebrisRecipe::new(Kind::Boulder, Environment::Forest),
            )),
            Some(DebrisDocument::new(
                "SnowBranch".into(),
                DebrisRecipe::new(Kind::Branch, Environment::Snow),
            )),
        ] {
            let mut studio = DebrisStudio::default();
            if let Some(document) = document {
                studio.open(document);
            }
            let mut fit = None;
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(260.0, 900.0),
                    )),
                    ..Default::default()
                };
                let _ = crate::theme::run(&ctx, input, |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let room = ui.available_rect_before_wrap();
                        studio.show(ui, None, &assets);
                        fit = Some((ui.min_rect(), room));
                    });
                });
            }
            let (used, room) = fit.unwrap();
            assert!(
                used.width() <= room.width() + 0.5,
                "drew {} wide in {}",
                used.width(),
                room.width()
            );
        }
    }

    #[test]
    fn an_edit_is_one_undo_step_and_new_seed_another() {
        let mut studio = DebrisStudio::default();
        studio.open(DebrisDocument::new(
            "ForestRock".into(),
            DebrisRecipe::new(Kind::Rock, Environment::Forest),
        ));
        studio.edit(|recipe| recipe.size = 3.0);
        studio.edit(|recipe| recipe.seed += 1);
        assert_eq!(studio.steps(), (2, 0));
        assert!(studio.undo());
        assert_eq!(studio.document.as_ref().unwrap().recipe.seed, 0);
        assert!(studio.undo());
        assert_eq!(
            studio.document.as_ref().unwrap().recipe,
            DebrisRecipe::new(Kind::Rock, Environment::Forest)
        );
        assert!(!studio.undo());
        assert!(studio.redo());
        assert_eq!(studio.document.as_ref().unwrap().recipe.size, 3.0);
        assert_eq!(thousands(12_288), "12,288");
    }
}
