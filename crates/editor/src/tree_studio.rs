//! The Tree Studio tab (foliage plan T5b): a tree recipe (`.axtree`) with
//! every setting a person shapes a tree with, in the manner of SpeedTree's
//! editor (our own): its species, size and trunk, each level of branches,
//! its bark and its leaves, their look and colour, and a live preview with
//! how many triangles each copy has.
//!
//! Each edit grows the tree again on another thread ([`grow_job`]) and,
//! when it's grown, the app hands the model to the shared `Assets` under the
//! recipe's own model (`assets/trees/<Name>.glb`), so every tree of that
//! kind in the scene changes at once, as a material edit does. The recipe
//! and model are written with the project's Save, or the tab's own.
//!
//! Edits have their own undo while the pointer is over the tab: dragging a
//! slider is one step however many frames it takes.

mod gallery;

use std::sync::mpsc;

use axcenity_editor_tools::object_viewer::ObjectViewer;
use axcenity_procedural::tree::recipe::MAX_LEVELS;
use axcenity_procedural::tree::{
    BARK_LOOKS, BarkLook, BranchLevel, Curve, Growth, GrowthMethod, HEIGHT_RANGE, LEAF_LOOKS,
    LeafLook, Preset, TreeRecipe,
};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use crate::color_palette;
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets::{self, Role, Tip};

pub use gallery::{Gallery, PICTURE_SIZE, Picture, Subject};

/// Where a project keeps its grown trees.
pub const TREES_FOLDER: &str = "assets/trees";

/// Below this width, the preview goes above the settings.
const STACK_BELOW: f32 = 640.0;
/// The preview's height when it's above the settings.
const STACKED_PREVIEW_HEIGHT: f32 = 260.0;
/// The most undo steps kept.
const UNDO_STEPS: usize = 100;

/// A tree as grown for the tab: the model's file, the model, and what the
/// readout says about it.
pub struct Grown {
    /// The recipe it was grown from.
    pub recipe: TreeRecipe,
    /// The `.glb` file's bytes, written on Save.
    pub glb: Vec<u8>,
    pub model: axcenity_assets::Model,
    pub stats: GrowStats,
}

/// What the readout shows of a grown tree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GrowStats {
    /// Triangles of the most detailed copy, then of each simpler one.
    pub triangles: Vec<usize>,
    /// Its size in units: width, height, depth.
    pub size: [f32; 3],
    /// How long it took to grow, in milliseconds.
    pub millis: u128,
}

/// One recipe file, as edited.
pub struct TreeDocument {
    /// Its project path, `assets/trees/<Name>.axtree`.
    pub path: String,
    pub recipe: TreeRecipe,
    /// The recipe as last read or written.
    saved: TreeRecipe,
    undo: Vec<TreeRecipe>,
    redo: Vec<TreeRecipe>,
    /// Unsaved whatever its recipe: a copy whose model isn't written yet.
    forced_unsaved: bool,
    /// The last tree grown from it, when it was grown from the recipe as it
    /// is now or before (its bytes are written on Save).
    pub grown: Option<(TreeRecipe, Vec<u8>)>,
}

impl TreeDocument {
    pub fn new(path: String, recipe: TreeRecipe) -> Self {
        Self {
            path,
            saved: recipe.clone(),
            recipe,
            undo: Vec::new(),
            redo: Vec::new(),
            forced_unsaved: false,
            grown: None,
        }
    }

    pub fn unsaved(&self) -> bool {
        self.forced_unsaved || self.recipe != self.saved
    }

    /// The model grown from it, next to it.
    pub fn mesh_id(&self) -> String {
        model_of(&self.path)
    }

    /// Notes the recipe as written.
    pub fn mark_saved(&mut self) {
        self.saved = self.recipe.clone();
        self.forced_unsaved = false;
    }

    /// Notes it as having changes to write, whatever its recipe.
    pub fn mark_unsaved(&mut self) {
        self.forced_unsaved = true;
    }

    /// The species its recipe was started from, by its name; an oak for one
    /// whose name is its own.
    pub fn species(&self) -> Preset {
        species_named(&self.recipe.name).unwrap_or(Preset::Oak)
    }
}

/// The model file grown from the recipe at `path`.
pub fn model_of(path: &str) -> String {
    match path.strip_suffix(".axtree") {
        Some(stem) => format!("{stem}.glb"),
        None => path.to_owned(),
    }
}

/// Whether `mesh_id` is a model grown from a recipe in the project's trees
/// folder (`assets/trees/<Name>.glb`).
pub fn is_tree_model(mesh_id: &str) -> bool {
    mesh_id
        .strip_prefix("assets/trees/")
        .and_then(|file| file.strip_suffix(".glb"))
        .is_some_and(|stem| !stem.is_empty() && !stem.contains('/'))
}

/// The species called `name` ("Oak", "Dead Tree"), if one is.
pub fn species_named(name: &str) -> Option<Preset> {
    Preset::ALL
        .into_iter()
        .find(|preset| preset.name().eq_ignore_ascii_case(name.trim()))
}

/// What the tab asks the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum TreeAction {
    /// Open (making it first if the project hasn't one) the recipe of this
    /// species.
    OpenSpecies(Preset),
    /// Open the project's recipe at this project path.
    OpenRecipe(String),
    /// Write the recipe and its model now.
    Save,
    /// Write a copy of the recipe named this, and use it from now on (and
    /// for the selected trees that used the old one).
    SaveAs(String),
    /// Put the recipe back as it was last saved.
    Revert,
    /// Insert a tree of this recipe in front of the camera.
    Insert,
}

/// The tab's state.
#[derive(Default)]
pub struct TreeStudio {
    pub document: Option<TreeDocument>,
    /// The preview: the recipe's model alone.
    pub viewer: ObjectViewer,
    /// The tree being grown, and the recipe it's grown from.
    job: Option<(TreeRecipe, mpsc::Receiver<Result<Grown, String>>)>,
    /// The recipe the preview's model was grown from.
    shown: Option<TreeRecipe>,
    pub stats: Option<GrowStats>,
    /// Why the last tree couldn't be grown.
    pub error: Option<String>,
    /// The recipe before the edit going on now (a drag), for its undo step.
    edit_start: Option<TreeRecipe>,
    /// Which branch level's settings are shown.
    level: usize,
    /// The name typed for Save As, while it's open.
    save_as: Option<String>,
    hovered: bool,
    /// The species Insert > Tree grows when no recipe is open.
    pub species: Option<Preset>,
    /// The species and project trees to pick from, with their pictures.
    pub gallery: Gallery,
}

impl TreeStudio {
    pub fn has_pointer(&self) -> bool {
        self.hovered
    }

    pub fn unsaved(&self) -> bool {
        self.document.as_ref().is_some_and(TreeDocument::unsaved)
    }

    /// Opens `document`, in place of the one open (the app saves or keeps
    /// that one's edits first).
    pub fn open(&mut self, document: TreeDocument) {
        self.species = Some(document.species());
        self.document = Some(document);
        self.job = None;
        self.shown = None;
        self.stats = None;
        self.error = None;
        self.edit_start = None;
        self.level = 0;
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

    /// Notes an edit made outside the tab's controls (a species reset) as
    /// one undo step.
    pub fn edit(&mut self, change: impl FnOnce(&mut TreeRecipe)) {
        let Some(document) = &mut self.document else {
            return;
        };
        let before = document.recipe.clone();
        change(&mut document.recipe);
        if document.recipe != before {
            push_undo(document, before);
        }
    }

    /// Whether the open recipe should be grown again: it differs from
    /// what's shown and isn't being grown.
    pub fn needs_growing(&self) -> Option<&TreeRecipe> {
        let recipe = &self.document.as_ref()?.recipe;
        let growing = self.job.as_ref().map(|(recipe, _)| recipe);
        (self.shown.as_ref() != Some(recipe) && growing.is_none()).then_some(recipe)
    }

    /// Starts growing `recipe`, the work done by `grow` on another thread.
    pub fn start_growing(
        &mut self,
        recipe: TreeRecipe,
        grow: impl FnOnce(&TreeRecipe) -> Result<Grown, String> + Send + 'static,
    ) {
        let (send, receive) = mpsc::channel();
        let job_recipe = recipe.clone();
        std::thread::Builder::new()
            .name("tree studio".to_owned())
            .spawn(move || {
                let _ = send.send(grow(&job_recipe));
            })
            .expect("a thread starts");
        self.job = Some((recipe, receive));
    }

    /// The tree grown since last asked, if one is.
    pub fn take_grown(&mut self) -> Option<Result<Grown, String>> {
        let (_, receive) = self.job.as_ref()?;
        let result = match receive.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => Err("growing it stopped".to_owned()),
        };
        let (recipe, _) = self.job.take()?;
        self.shown = Some(recipe);
        Some(result)
    }

    /// Whether a tree is being grown.
    pub fn growing(&self) -> bool {
        self.job.is_some()
    }

    /// Waits for the tree being grown (tests and Save).
    pub fn wait(&mut self) -> Option<Result<Grown, String>> {
        let (recipe, receive) = self.job.take()?;
        let result = receive
            .recv()
            .unwrap_or_else(|_| Err("growing it stopped".to_owned()));
        self.shown = Some(recipe);
        Some(result)
    }

    /// Draws the tab. Returns what the app should do.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &axcenity_assets::Assets,
    ) -> Option<TreeAction> {
        self.hovered = ui.rect_contains_pointer(ui.max_rect());
        let mut action = None;
        self.gallery.poll(ui.ctx());
        if self.document.is_none() {
            // Scrolls, so a short strip still fits it.
            egui::ScrollArea::vertical()
                .id_salt("tree studio species")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let palette = theme::palette(ui.ctx());
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new("Pick a tree to shape")
                            .size(theme::type_scale::TITLE)
                            .color(palette.text_strong),
                    );
                    ui.label(
                        egui::RichText::new(
                            "Each picture is the tree as it starts. Open one to change its \
                             size, branches, bark and leaves.",
                        )
                        .color(palette.text_weak),
                    );
                    ui.add_space(10.0);
                    self.gallery.show(ui, None, card_width(ui), &mut action);
                });
            return action;
        }
        self.toolbar(ui, &mut action);
        let before = self.document.as_ref().map(|d| d.recipe.clone());
        responsive::split(ui, STACK_BELOW, 0.42, |ui, pane| match pane {
            0 => {
                egui::ScrollArea::vertical()
                    .id_salt("tree studio settings")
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

    /// One undo step per edit: the recipe before an edit is kept until
    /// the pointer is let go and no field is being typed in.
    fn note_edit(&mut self, ui: &egui::Ui, before: Option<TreeRecipe>) {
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
        let busy = ui.input(|input| input.pointer.any_down())
            || ui.ctx().memory(|memory| memory.focused().is_some());
        if !busy
            && let Some(start) = self.edit_start.take()
            && start != document.recipe
        {
            push_undo(document, start);
        }
    }

    fn toolbar(&mut self, ui: &mut egui::Ui, action: &mut Option<TreeAction>) {
        let palette = theme::palette(ui.ctx());
        let Some(document) = &self.document else {
            return;
        };
        let name = document
            .path
            .rsplit('/')
            .next()
            .unwrap_or(&document.path)
            .to_owned();
        let unsaved = document.unsaved();
        let species = document.species();
        let open = Subject::Recipe(document.path.clone());
        let (can_undo, can_redo) = (!document.undo.is_empty(), !document.redo.is_empty());
        responsive::toolbar(ui, |ui| {
            let title = if unsaved { format!("{name} •") } else { name };
            ui.label(egui::RichText::new(title).strong());
            widgets::menu_button(ui, Some(icons::TREE), "Species", |ui| {
                ui.set_width(4.0 * 104.0 + 3.0 * 8.0);
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| self.gallery.show(ui, Some(&open), 104.0, action));
                if action.is_some() {
                    ui.close();
                }
            });
            if widgets::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, "Undo (Ctrl+Z)", false)
                .clicked()
                && can_undo
            {
                self.undo();
            }
            if widgets::icon_button(ui, icons::ARROW_CLOCKWISE, "Redo (Ctrl+Y)", false).clicked()
                && can_redo
            {
                self.redo();
            }
            if widgets::icon_button(
                ui,
                icons::DICE_FIVE,
                "New seed: another tree of the same recipe",
                false,
            )
            .clicked()
            {
                self.edit(|recipe| recipe.seed = new_seed(recipe.seed));
            }
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::ARROW_U_UP_LEFT),
                    "Reset",
                    &palette,
                ))
                .tip(format!(
                    "Put every setting back to the {}'s own (one undo step).",
                    species.name()
                ))
                .clicked()
            {
                let name = self
                    .document
                    .as_ref()
                    .map(|d| d.recipe.name.clone())
                    .unwrap_or_default();
                self.edit(|recipe| {
                    *recipe = TreeRecipe::preset(species);
                    recipe.name = name;
                });
            }
            if ui
                .add_enabled(
                    unsaved,
                    widgets::button(Role::Primary, Some(icons::FLOPPY_DISK), "Save", &palette),
                )
                .tip("Write the recipe and its model into the project's assets/trees.")
                .clicked()
            {
                *action = Some(TreeAction::Save);
            }
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::COPY),
                    "Save as new",
                    &palette,
                ))
                .tip(
                    "Save these settings as a new kind of tree, so other trees keep theirs. \
                     Selected trees of this kind change to the new one.",
                )
                .clicked()
            {
                self.save_as = Some(format!("{} 2", self.document_name()));
            }
            if ui
                .add(widgets::button(
                    Role::Secondary,
                    Some(icons::PLUS),
                    "Insert",
                    &palette,
                ))
                .tip("Insert a tree of this kind in front of the camera.")
                .clicked()
            {
                *action = Some(TreeAction::Insert);
            }
            if unsaved
                && ui
                    .add(widgets::button(Role::Ghost, None, "Revert", &palette))
                    .tip("Put the recipe back as it was last saved.")
                    .clicked()
            {
                *action = Some(TreeAction::Revert);
            }
        });
        if let Some(typed) = &mut self.save_as {
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                ui.label("New kind's name:");
                let field = ui.add(egui::TextEdit::singleline(typed).desired_width(160.0));
                let name = clean_name(typed);
                let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui
                    .add_enabled(
                        !name.is_empty(),
                        widgets::button(Role::Primary, None, "Save", &palette),
                    )
                    .clicked()
                    || (enter && !name.is_empty())
                {
                    *action = Some(TreeAction::SaveAs(name));
                    close = true;
                }
                if ui
                    .add(widgets::button(Role::Ghost, None, "Cancel", &palette))
                    .clicked()
                {
                    close = true;
                }
            });
            if close {
                self.save_as = None;
            }
        }
        // The readout: how big, how heavy, how quick.
        let note = match (&self.stats, &self.error) {
            (_, Some(error)) => {
                egui::RichText::new(format!("Can't grow it: {error}")).color(palette.error)
            }
            (Some(stats), None) => {
                let copies: Vec<String> =
                    stats.triangles[1..].iter().map(|t| thousands(*t)).collect();
                let mut text = format!(
                    "{:.0} units tall, {:.0} wide · {} triangles",
                    stats.size[1],
                    stats.size[0].max(stats.size[2]),
                    thousands(stats.triangles.first().copied().unwrap_or(0)),
                );
                if !copies.is_empty() {
                    text.push_str(&format!(" (farther: {})", copies.join(", ")));
                }
                text.push_str(&format!(" · grown in {} ms", stats.millis));
                if self.growing() {
                    text.push_str(" · growing…");
                }
                egui::RichText::new(text).color(palette.text_weak)
            }
            (None, None) => egui::RichText::new("Growing…").color(palette.text_weak),
        };
        ui.label(note.size(theme::type_scale::SMALL));
    }

    fn document_name(&self) -> String {
        self.document
            .as_ref()
            .and_then(|d| d.path.rsplit('/').next())
            .and_then(|file| file.strip_suffix(".axtree"))
            .unwrap_or("Tree")
            .to_owned()
    }

    fn preview(
        &mut self,
        ui: &mut egui::Ui,
        render_state: Option<&RenderState>,
        assets: &axcenity_assets::Assets,
    ) {
        if self.viewer.is_empty() {
            let palette = theme::palette(ui.ctx());
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new("Growing the tree…").color(palette.text_weak));
            });
            return;
        }
        self.viewer.ui(ui, render_state, assets);
        if self.growing() {
            ui.ctx().request_repaint();
        }
    }

    fn settings(&mut self, ui: &mut egui::Ui, action: &mut Option<TreeAction>) {
        let _ = action;
        let level_count;
        {
            let Some(document) = &mut self.document else {
                return;
            };
            // How much taller than its trunk the last grown tree stood:
            // the crown reaches above it or droops below. Its shape keeps
            // this as it's scaled, so Height can be the whole tree's.
            let reach = match (&document.grown, &self.stats) {
                (Some((grown, _)), Some(stats)) if grown.trunk.length > 0.0 => {
                    (stats.size[1] / grown.trunk.length).clamp(0.5, 4.0)
                }
                _ => 1.0,
            };
            let recipe = &mut document.recipe;
            widgets::section(icons::RULER, "Size and trunk")
                .id_salt("tree size")
                .show(ui, |ui| size_and_trunk(ui, recipe, reach));
            level_count = recipe.levels.len();
        }
        self.level = self.level.min(level_count.saturating_sub(1));
        let level = &mut self.level;
        let Some(document) = &mut self.document else {
            return;
        };
        let recipe = &mut document.recipe;
        widgets::section(icons::TREE_STRUCTURE, "Branches")
            .id_salt("tree branches")
            .show(ui, |ui| branches(ui, recipe, level));
        widgets::section(icons::TREE, "Bark")
            .id_salt("tree bark")
            .show(ui, |ui| bark(ui, recipe));
        widgets::section(icons::LEAF, "Leaves")
            .id_salt("tree leaves")
            .show(ui, |ui| leaves(ui, recipe));
        widgets::section(icons::GAUGE, "Detail")
            .id_salt("tree detail")
            .default_open(false)
            .show(ui, |ui| detail(ui, recipe));
    }
}

fn push_undo(document: &mut TreeDocument, before: TreeRecipe) {
    document.undo.push(before);
    if document.undo.len() > UNDO_STEPS {
        document.undo.remove(0);
    }
    document.redo.clear();
}

/// A name for a new kind of tree: letters, digits, spaces, `-` and `_`,
/// trimmed.
pub fn clean_name(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Another seed, from the last one.
fn new_seed(seed: u64) -> u64 {
    // A fixed step of the golden ratio: different every press, and the
    // same presses give the same seeds.
    seed.wrapping_add(0x9E37_79B9_7F4A_7C15) % 1_000_000
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// How wide a gallery card is on the empty tab: about four across, kept
/// between a small and a large card.
fn card_width(ui: &egui::Ui) -> f32 {
    let room = ui.available_width();
    let across = (room / 150.0).floor().clamp(2.0, 6.0);
    ((room - (across - 1.0) * 8.0) / across).clamp(96.0, 170.0)
}

/// A name in a form, with what it does on hover.
fn name(ui: &mut egui::Ui, text: &str, hint: &str) {
    let palette = theme::palette(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(text).color(palette.text_secondary)).extend())
        .tip(hint);
}

/// A number slider row in a form.
fn number(
    ui: &mut egui::Ui,
    text: &str,
    hint: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) {
    name(ui, text, hint);
    ui.add(
        egui::Slider::new(value, range)
            .suffix(suffix)
            .max_decimals(2)
            .clamping(egui::SliderClamping::Never),
    )
    .tip(hint);
    ui.end_row();
}

/// A share from 0 to 1, shown as a percentage.
fn share(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut f32) {
    name(ui, text, hint);
    let mut percent = *value * 100.0;
    if ui
        .add(
            egui::Slider::new(&mut percent, 0.0..=100.0)
                .suffix("%")
                .max_decimals(0),
        )
        .tip(hint)
        .changed()
    {
        *value = percent / 100.0;
    }
    ui.end_row();
}

fn count(
    ui: &mut egui::Ui,
    text: &str,
    hint: &str,
    value: &mut u32,
    range: std::ops::RangeInclusive<u32>,
) {
    name(ui, text, hint);
    ui.add(egui::Slider::new(value, range)).tip(hint);
    ui.end_row();
}

fn toggle(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut bool) {
    name(ui, text, hint);
    ui.checkbox(value, "").tip(hint);
    ui.end_row();
}

/// A linear colour picked as sRGB.
fn color(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut [f32; 3]) {
    name(ui, text, hint);
    let mut srgb = value.map(egui::ecolor::gamma_u8_from_linear_f32);
    if color_palette::edit_srgb(ui, &mut srgb).tip(hint).changed() {
        *value = srgb.map(egui::ecolor::linear_f32_from_gamma_u8);
    }
    ui.end_row();
}

/// `reach` is how many times its trunk's length the whole tree stands.
fn size_and_trunk(ui: &mut egui::Ui, recipe: &mut TreeRecipe, reach: f32) {
    responsive::form(ui, "tree size form", |ui| {
        name(
            ui,
            "Height",
            "How tall the whole tree stands. It scales as one, keeping its shape; \
             leaves keep their size.",
        );
        let mut height = recipe.height() * reach;
        let range = HEIGHT_RANGE.0 * reach..=HEIGHT_RANGE.1 * reach;
        if ui
            .add(
                egui::Slider::new(&mut height, range)
                    .logarithmic(true)
                    .suffix(" units")
                    .max_decimals(1),
            )
            .changed()
        {
            recipe.set_height(height / reach);
        }
        ui.end_row();
        let trunk = &mut recipe.trunk;
        number(
            ui,
            "Thickness",
            "The trunk's radius at the ground, before its flare.",
            &mut trunk.radius,
            0.05..=6.0,
            " units",
        );
        share(
            ui,
            "Taper",
            "How thick the trunk still is at its tip, as a share of its base.",
            &mut trunk.tip_radius,
        );
        number(
            ui,
            "Lean",
            "How far the trunk leans from upright, toward a random side.",
            &mut trunk.lean,
            0.0..=45.0,
            "°",
        );
        number(
            ui,
            "Wander",
            "How far the trunk bends from side to side as it grows.",
            &mut trunk.wobble,
            0.0..=5.0,
            " units",
        );
        number(
            ui,
            "Root flare",
            "How much wider the trunk spreads right at the ground.",
            &mut trunk.flare,
            0.0..=2.0,
            "×",
        );
        number(
            ui,
            "Buttresses",
            "How far the root ridges at the trunk's foot stand out.",
            &mut trunk.buttress,
            0.0..=1.5,
            "×",
        );
        count(
            ui,
            "Buttress count",
            "How many root ridges go round the foot.",
            &mut trunk.buttress_count,
            0..=12,
        );
        toggle(
            ui,
            "Snapped top",
            "The trunk's top is snapped off into splinters, as a dead tree's.",
            &mut trunk.broken,
        );
        share(
            ui,
            "Thickening",
            "How much each limb thickens to carry those beyond it, so the trunk widens \
             under a big crown (the pipe model).",
            &mut recipe.pipe,
        );
        name(
            ui,
            "Seed",
            "Picks every random choice: another seed grows another tree of the same recipe.",
        );
        let mut seed = recipe.seed;
        if ui
            .add(egui::DragValue::new(&mut seed).range(0..=999_999))
            .changed()
        {
            recipe.seed = seed;
        }
        ui.end_row();
    });
}

fn branches(ui: &mut egui::Ui, recipe: &mut TreeRecipe, selected: &mut usize) {
    responsive::toolbar(ui, |ui| {
        let grown = recipe.growth.grown();
        if widgets::chip(ui, "Grown", grown)
            .tip(
                "Limbs compete for room in the crown's shape, forking where there's space                  and shedding shoots in the shade, as a real broadleaf grows. Every seed is                  its own tree.",
            )
            .clicked()
        {
            recipe.growth.method = GrowthMethod::Grown;
        }
        if widgets::chip(ui, "In levels", !grown)
            .tip(
                "Limbs set out level by level at the angles and counts you give: regular, as trees \
                 saved before grown trees are.",
            )
            .clicked()
        {
            recipe.growth.method = GrowthMethod::Levels;
        }
    });
    if recipe.growth.grown() {
        crown(ui, &mut recipe.growth);
        return;
    }
    let palette = theme::palette(ui.ctx());
    responsive::toolbar(ui, |ui| {
        for (index, level) in recipe.levels.iter().enumerate() {
            if widgets::chip(ui, &level.name, *selected == index)
                .tip(format!(
                    "Level {} of branches: grows on the {}.",
                    index + 1,
                    if index == 0 {
                        "trunk".to_owned()
                    } else {
                        recipe.levels[index - 1].name.to_lowercase()
                    }
                ))
                .clicked()
            {
                *selected = index;
            }
        }
        if recipe.levels.len() < MAX_LEVELS
            && widgets::icon_button(
                ui,
                icons::PLUS,
                "Add a finer level of branches on the last one",
                false,
            )
            .clicked()
        {
            let finer = recipe
                .levels
                .last()
                .map_or_else(BranchLevel::default, |last| BranchLevel {
                    name: "Twigs".to_owned(),
                    count: (last.count / 2).max(3),
                    length: (last.length * 0.8).min(0.5),
                    terminal: true,
                    ..last.clone()
                });
            recipe.levels.push(finer);
            *selected = recipe.levels.len() - 1;
        }
        if !recipe.levels.is_empty()
            && widgets::icon_button(ui, icons::MINUS, "Take off the finest level", false).clicked()
        {
            recipe.levels.pop();
        }
    });
    let Some(level) = recipe.levels.get_mut(*selected) else {
        ui.label(
            egui::RichText::new("No branches: a bare trunk. Add a level with +.")
                .color(palette.text_weak),
        );
        return;
    };
    responsive::form(ui, ("tree level form", *selected), |ui| {
        name(ui, "Name", "What this level is called here.");
        ui.text_edit_singleline(&mut level.name);
        ui.end_row();
        count(
            ui,
            "Count",
            "How many grow on each limb of the level below (or the trunk).",
            &mut level.count,
            0..=80,
        );
        share(
            ui,
            "Start",
            "Where along the limb below they start growing.",
            &mut level.start,
        );
        share(
            ui,
            "End",
            "Where along the limb below they stop.",
            &mut level.end,
        );
        number(
            ui,
            "Angle",
            "Degrees between a branch and the limb it grows from.",
            &mut level.angle,
            0.0..=150.0,
            "°",
        );
        number(
            ui,
            "Angle spread",
            "How much each branch's angle varies, give or take.",
            &mut level.angle_spread,
            0.0..=60.0,
            "°",
        );
        number(
            ui,
            "Length",
            "A branch's length as a share of the limb it grows on.",
            &mut level.length,
            0.02..=2.5,
            "×",
        );
        crown_shape(ui, &mut level.length_along);
        share(
            ui,
            "Thickness",
            "A branch's radius where it starts, as a share of the limb's there.",
            &mut level.radius,
        );
        share(
            ui,
            "Taper",
            "How thick a branch still is at its tip, as a share of its start.",
            &mut level.tip_radius,
        );
        number(
            ui,
            "Droop",
            "How much branches bend down under their weight (weeping at 2 and more).",
            &mut level.gravity,
            0.0..=4.0,
            "",
        );
        number(
            ui,
            "Reach up",
            "How much branches bend up toward the light.",
            &mut level.upward,
            0.0..=2.0,
            "",
        );
        share(
            ui,
            "Crookedness",
            "How much branches wander as they grow.",
            &mut level.randomness,
        );
        count(
            ui,
            "Whorls",
            "Grows branches in this many rings round the limb, evenly spaced, as a \
             conifer's; 0 spreads them one by one.",
            &mut level.whorls,
            0..=20,
        );
        share(
            ui,
            "Bare below",
            "Branches below this place on their limb are dead stubs.",
            &mut level.bare_below,
        );
        share(
            ui,
            "Snapped",
            "The share of branches snapped off short.",
            &mut level.broken,
        );
        toggle(
            ui,
            "Carry on at tip",
            "One branch also grows on from each limb's tip, so none ends bare.",
            &mut level.terminal,
        );
        number(
            ui,
            "Turn",
            "Degrees each branch is turned round its limb from the last (137.5 spreads \
             them evenly).",
            &mut level.roll,
            0.0..=360.0,
            "°",
        );
    });
}

/// A grown tree's crown and how its limbs compete for it.
fn crown(ui: &mut egui::Ui, growth: &mut Growth) {
    responsive::form(ui, "tree crown form", |ui| {
        share(
            ui,
            "Crown starts",
            "How far up the trunk the crown starts: bare trunk below it.",
            &mut growth.crown_base,
        );
        number(
            ui,
            "Crown width",
            "The crown's widest half-width, as a share of the tree's height.",
            &mut growth.crown_width,
            0.05..=1.0,
            "",
        );
        share(
            ui,
            "Widest at",
            "Where the crown is widest, from its bottom to its top: low for a cone, high \
             for a vase.",
            &mut growth.widest,
        );
        number(
            ui,
            "Fullness",
            "How full the outline is: 1 a pointed diamond, 2 an oval, 4 a boxy dome or column.",
            &mut growth.fullness,
            1.0..=4.0,
            "",
        );
        share(
            ui,
            "Lobes",
            "How lumpy the outline is: 0 a smooth shape, more for boughs standing out of it.",
            &mut growth.lobes,
        );
        share(
            ui,
            "Gaps",
            "How much of the crown is left as open sky between the limbs.",
            &mut growth.gaps,
        );
        count(
            ui,
            "Tiers",
            "Grows the crown in this many flat tiers up the trunk with open air between, as a \
             conifer's whorls of boughs: Droop sags them, Upward turns their ends up and Lobes \
             makes them uneven. 0 fills the crown evenly.",
            &mut growth.tiers,
            0..=24,
        );
        count(
            ui,
            "Dead stubs",
            "How many snapped-off dead boughs are left on the bare trunk under the crown.",
            &mut growth.stubs,
            0..=24,
        );
        share(
            ui,
            "Leader",
            "How far up through the crown the trunk carries on as one stem: none for an \
             oak's spreading forks, all the way for a spire.",
            &mut growth.leader,
        );
        count(
            ui,
            "Density",
            "How many buds the limbs grow toward: more make a denser crown of finer limbs.",
            &mut growth.buds,
            200..=8000,
        );
        number(
            ui,
            "Upward",
            "How much shoots turn up toward the light.",
            &mut growth.up,
            0.0..=1.5,
            "",
        );
        number(
            ui,
            "Straightness",
            "How much a shoot keeps its own way: low for gnarled, winding limbs.",
            &mut growth.straightness,
            0.0..=1.5,
            "",
        );
        share(
            ui,
            "Crookedness",
            "How crooked the limbs are, bent this way and that as an old oak's; none leaves \
             smooth arcs.",
            &mut growth.crooked,
        );
        number(
            ui,
            "Droop",
            "How much the outer limbs hang, as a weeping tree's do.",
            &mut growth.droop,
            0.0..=1.5,
            "",
        );
        share(
            ui,
            "Self-pruning",
            "How many small shoots deep in the crown's shade are shed, leaving the big \
             limbs clean.",
            &mut growth.prune,
        );
        number(
            ui,
            "Limb thickness",
            "How quickly limbs thin at each fork: 2 keeps them stout out to the twigs, 3 \
             thins them fast.",
            &mut growth.exponent,
            1.8..=3.2,
            "",
        );
        number(
            ui,
            "Twigs",
            "Fine twigs along the outer shoots, per unit of their length.",
            &mut growth.twigs,
            0.0..=5.0,
            "",
        );
        number(
            ui,
            "Twig length",
            "How long each twig is.",
            &mut growth.twig_length,
            0.1..=6.0,
            " units",
        );
        number(
            ui,
            "Twig droop",
            "How far the twigs hang: high for a willow's whips.",
            &mut growth.twig_droop,
            0.0..=2.5,
            "",
        );
    });
}

/// A level's length along its parent as three values, low, middle and
/// high: longer low makes a cone, longer in the middle a dome.
fn crown_shape(ui: &mut egui::Ui, curve: &mut Curve) {
    name(
        ui,
        "Crown shape",
        "Branch length at the bottom, middle and top of the limb they grow on: longest at \
         the bottom makes a cone, in the middle a dome, at the top a vase.",
    );
    let mut values = [curve.at(0.0), curve.at(0.5), curve.at(1.0)];
    let mut changed = false;
    ui.horizontal(|ui| {
        for (value, hint) in values.iter_mut().zip(["Bottom", "Middle", "Top"]) {
            changed |= ui
                .add(
                    egui::DragValue::new(value)
                        .range(0.0..=2.0)
                        .speed(0.01)
                        .max_decimals(2),
                )
                .tip(format!("{hint}: branch length × this"))
                .changed();
        }
    });
    if changed {
        *curve = Curve::new(&[[0.0, values[0]], [0.5, values[1]], [1.0, values[2]]]);
    }
    ui.end_row();
}

fn bark(ui: &mut egui::Ui, recipe: &mut TreeRecipe) {
    let bark = &mut recipe.bark;
    responsive::form(ui, "tree bark form", |ui| {
        name(ui, "Look", "The bark's picture and relief.");
        let current = BarkLook::of(bark);
        let shown = current.map_or("Project's own", |i| BARK_LOOKS[i].name);
        egui::ComboBox::from_id_salt("tree bark look")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (index, look) in BARK_LOOKS.iter().enumerate() {
                    if ui
                        .selectable_label(current == Some(index), look.name)
                        .clicked()
                    {
                        look.apply(bark);
                    }
                }
            });
        ui.end_row();
        color(
            ui,
            "Colour",
            "Tints the bark's picture (white leaves it as it is).",
            &mut bark.color,
        );
        number(
            ui,
            "Tiling around",
            "Units one copy of the picture covers around a limb.",
            &mut bark.uv_tile[0],
            0.25..=20.0,
            " units",
        );
        number(
            ui,
            "Tiling along",
            "Units one copy of the picture covers along a limb.",
            &mut bark.uv_tile[1],
            0.25..=40.0,
            " units",
        );
        number(
            ui,
            "Twist",
            "Degrees the bark's grain spirals round a limb per unit.",
            &mut bark.twist,
            -10.0..=10.0,
            "°",
        );
        share(
            ui,
            "Weathering",
            "How grey and stripped the bark is on the highest, thinnest limbs.",
            &mut bark.weathering,
        );
        share(
            ui,
            "Roughness",
            "How matte the bark is.",
            &mut bark.roughness,
        );
    });
}

/// Leaf colours people reach for, by season, as linear colours for a
/// paintable leaf.
/// Measured from photographs of real foliage: a leaf is darker and
/// yellower than it seems (sRGB about 80, 96, 40 for summer green).
const SEASON_COLORS: [(&str, [f32; 3]); 6] = [
    ("Spring", [0.127, 0.188, 0.021]),
    ("Summer", [0.08, 0.117, 0.021]),
    ("Dark", [0.026, 0.048, 0.017]),
    ("Gold", [0.376, 0.188, 0.013]),
    ("Orange", [0.352, 0.061, 0.01]),
    ("Red", [0.188, 0.013, 0.01]),
];

fn leaves(ui: &mut egui::Ui, recipe: &mut TreeRecipe) {
    let palette = theme::palette(ui.ctx());
    let leaves = &mut recipe.leaves;
    ui.checkbox(&mut leaves.enabled, "Leaves")
        .tip("Off: a bare tree, as in winter or a dead one.");
    if !leaves.enabled {
        return;
    }
    let current = LeafLook::of(leaves);
    let paintable = current.is_some_and(|i| LEAF_LOOKS[i].paintable);
    responsive::form(ui, "tree leaves form", |ui| {
        name(
            ui,
            "Look",
            "The leaves' picture: twigs of broad leaves or needles at their real size, \
             or plain blades.",
        );
        let shown = current.map_or("Project's own", |i| LEAF_LOOKS[i].name);
        egui::ComboBox::from_id_salt("tree leaf look")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                for (index, look) in LEAF_LOOKS.iter().enumerate() {
                    if ui
                        .selectable_label(current == Some(index), look.name)
                        .clicked()
                    {
                        look.apply(leaves);
                    }
                }
            });
        ui.end_row();
        color(
            ui,
            "Colour",
            if paintable {
                "The leaves' colour."
            } else {
                "Tints the leaves' picture. Pick a look that takes any colour, or a \
                 season below, to set any colour."
            },
            &mut leaves.color,
        );
        name(
            ui,
            "Season",
            "Sets the leaves' colour, picking a look that takes any colour.",
        );
        ui.horizontal_wrapped(|ui| {
            for (season, color) in SEASON_COLORS {
                let fill = egui::Color32::from_rgb(
                    egui::ecolor::gamma_u8_from_linear_f32(color[0]),
                    egui::ecolor::gamma_u8_from_linear_f32(color[1]),
                    egui::ecolor::gamma_u8_from_linear_f32(color[2]),
                );
                let swatch = egui::Button::new("")
                    .fill(fill)
                    .min_size(egui::vec2(20.0, 20.0))
                    .corner_radius(theme::radius::CONTROL);
                if ui.add(swatch).tip(season).clicked() {
                    paint_leaves(leaves, color);
                }
            }
        });
        ui.end_row();
        number(
            ui,
            "Twig size",
            "How long each leafy twig is (its leaves keep their real size within it).",
            &mut leaves.size,
            0.05..=4.0,
            " units",
        );
        share(
            ui,
            "Size variation",
            "How much twigs' sizes vary, give or take.",
            &mut leaves.size_jitter,
        );
        share(
            ui,
            "Width",
            "A twig's width as a share of its length.",
            &mut leaves.width,
        );
        number(
            ui,
            "Density",
            "Clusters of leafy twigs per place on a branch, on average.",
            &mut leaves.clusters,
            0.0..=12.0,
            "",
        );
        count(
            ui,
            "Per cluster",
            "Leafy twigs in each cluster, fanned round its stalk.",
            &mut leaves.per_cluster,
            1..=16,
        );
        number(
            ui,
            "Spread",
            "Degrees each twig leans out from its cluster's stalk.",
            &mut leaves.spread,
            0.0..=120.0,
            "°",
        );
        share(
            ui,
            "Hang",
            "How far a twig's tip hangs down, as a share of its length.",
            &mut leaves.droop,
        );
        share(
            ui,
            "Fold",
            "How far a twig's sides fold up along its middle.",
            &mut leaves.fold,
        );
        share(
            ui,
            "Face out",
            "How far each cluster turns to face out of the crown.",
            &mut leaves.face_out,
        );
        share(
            ui,
            "Start along twigs",
            "Where leaves start along the finest twigs.",
            &mut leaves.twig_start,
        );
        share(
            ui,
            "Gaps",
            "How much of the crown's inside is left as air pockets.",
            &mut leaves.pockets,
        );
        share(
            ui,
            "Shade thinning",
            "How many clusters deep in the crown's own shade are left out.",
            &mut leaves.shade_thinning,
        );
        share(
            ui,
            "Translucency",
            "How much light passes through a leaf from behind.",
            &mut leaves.translucency,
        );
        number(
            ui,
            "Flutter",
            "How far each leaf shivers in the wind.",
            &mut leaves.flutter,
            0.0..=0.5,
            " units",
        );
        toggle(
            ui,
            "Evergreen",
            "Keeps its leaves all year: Lighting's Season neither turns nor drops them. \
             Needles always do.",
            &mut leaves.evergreen,
        );
    });
    if !paintable && current.is_some() {
        ui.label(
            egui::RichText::new(
                "This look's picture has its own colour, which Colour tints. Seasons switch to \
                 a look that takes any colour.",
            )
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
        );
    }
}

/// Makes the leaves `color`, switching to the paintable look of their kind
/// (needles stay needles, small leaves small) when theirs has its own colour.
pub fn paint_leaves(leaves: &mut axcenity_procedural::tree::Leaves, color: [f32; 3]) {
    let current = LeafLook::of(leaves);
    let paintable = current.is_some_and(|i| LEAF_LOOKS[i].paintable);
    if !paintable {
        let wanted = if leaves.texture.contains("needles") {
            "Needles (any colour)"
        } else if leaves.texture.contains("small_sprays") {
            "Small (any colour)"
        } else {
            "Broad (any colour)"
        };
        if let Some(look) = LEAF_LOOKS.iter().find(|look| look.name == wanted) {
            look.apply(leaves);
        }
    }
    leaves.color = color;
}

fn detail(ui: &mut egui::Ui, recipe: &mut TreeRecipe) {
    let mesh = &mut recipe.mesh;
    responsive::form(ui, "tree detail form", |ui| {
        count(
            ui,
            "Triangles",
            "The most the nearest copy may have: the thinnest limbs are left out until it \
             fits. Farther copies have their own budgets.",
            &mut mesh.triangles,
            2_000..=200_000,
        );
        number(
            ui,
            "Ring spacing",
            "Units between the rings along a limb: smaller is smoother and heavier.",
            &mut mesh.segment_length,
            0.2..=4.0,
            " units",
        );
        number(
            ui,
            "Thinnest limb",
            "Limbs thinner than this aren't made, nor anything on them.",
            &mut mesh.min_radius,
            0.002..=0.5,
            " units",
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_species_is_found_by_its_name_and_its_model_beside_its_recipe() {
        assert_eq!(species_named("dead tree"), Some(Preset::Dead));
        assert_eq!(species_named("My Oak"), None);
        assert_eq!(model_of("assets/trees/Oak.axtree"), "assets/trees/Oak.glb");
        assert_eq!(clean_name("  My/Oak?  2 "), "MyOak  2");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(12), "12");
    }

    #[test]
    fn a_season_colour_switches_to_leaves_that_take_any_colour() {
        let mut oak = TreeRecipe::preset(Preset::Oak);
        paint_leaves(&mut oak.leaves, [0.6, 0.16, 0.02]);
        let look = LeafLook::of(&oak.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Broad (any colour)");
        assert_eq!(oak.leaves.color, [0.6, 0.16, 0.02]);
        let mut pine = TreeRecipe::preset(Preset::Pine);
        paint_leaves(&mut pine.leaves, [0.1, 0.2, 0.1]);
        let look = LeafLook::of(&pine.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Needles (any colour)");
        let mut birch = TreeRecipe::preset(Preset::Birch);
        paint_leaves(&mut birch.leaves, [0.08, 0.11, 0.06]);
        let look = LeafLook::of(&birch.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Small (any colour)");
    }

    #[test]
    fn edits_undo_and_redo_one_step_at_a_time() {
        let mut studio = TreeStudio::default();
        studio.open(TreeDocument::new(
            "assets/trees/Oak.axtree".to_owned(),
            TreeRecipe::preset(Preset::Oak),
        ));
        studio.edit(|recipe| recipe.set_height(40.0));
        studio.edit(|recipe| recipe.leaves.enabled = false);
        assert!(studio.unsaved());
        assert!(studio.undo());
        let recipe = &studio.document.as_ref().unwrap().recipe;
        assert!(recipe.leaves.enabled && (recipe.height() - 40.0).abs() < 1e-3);
        assert!(studio.undo() && !studio.undo());
        assert!(!studio.unsaved());
        assert!(studio.redo() && studio.redo() && !studio.redo());
        assert!(!studio.document.as_ref().unwrap().recipe.leaves.enabled);
    }
}
