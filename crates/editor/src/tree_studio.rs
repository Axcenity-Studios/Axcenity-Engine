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

use axcenity_locale::{tr, tr_args, tr_key};
use std::sync::mpsc;

use axcenity_editor_kit::numeric;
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

    /// Its recipe's file name without `.axtree`, such as "Oak".
    pub fn name(&self) -> String {
        let file = self.path.rsplit('/').next().unwrap_or(&self.path);
        file.strip_suffix(".axtree").unwrap_or(file).to_owned()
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

    /// What Reset puts it back to: its species' recipe, at its street size
    /// for a street-size tree (`MapleStreet`, [`TreeRecipe::street_size`]).
    pub fn species_recipe(&self) -> TreeRecipe {
        let species = self.species();
        street_species(&self.name())
            .filter(|street| *street == species)
            .and_then(TreeRecipe::street_size)
            .unwrap_or_else(|| TreeRecipe::preset(species))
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

/// The file stem of `preset`'s street-size recipe ([`TreeRecipe::street_size`]),
/// such as `MapleStreet`.
pub fn street_stem(preset: Preset) -> String {
    format!("{}Street", preset.file_stem())
}

/// The species whose street size `stem` (a recipe's file stem) is, if it's
/// one.
pub fn street_species(stem: &str) -> Option<Preset> {
    Preset::ALL.into_iter().find(|preset| {
        TreeRecipe::street_size(*preset).is_some()
            && street_stem(*preset).eq_ignore_ascii_case(stem.trim())
    })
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
    /// Whether a setting is being dragged: the tree is grown when it's let
    /// go ([`needs_growing`](Self::needs_growing)).
    dragging: bool,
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

    /// How many steps Undo and Redo have in the open recipe (EA03-1).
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
    /// what's shown, isn't being grown, and no setting is being dragged.
    ///
    /// Not while a slider is dragged: a grown tree is grown afresh from its
    /// buds, so each small step of a drag is a different tree, and growing
    /// one every few frames made the preview flicker from tree to tree
    /// (showcase draft 6, the Oak's Crown width). Let go, it grows once.
    pub fn needs_growing(&self) -> Option<&TreeRecipe> {
        let recipe = &self.document.as_ref()?.recipe;
        let growing = self.job.as_ref().map(|(recipe, _)| recipe);
        (self.shown.as_ref() != Some(recipe) && growing.is_none() && !self.dragging)
            .then_some(recipe)
    }

    /// Whether the open recipe was changed by a drag that's still going on,
    /// so the tree shown is the one from before it.
    pub fn waiting_for_drag(&self) -> bool {
        self.dragging
            && self
                .document
                .as_ref()
                .is_some_and(|document| self.shown.as_ref() != Some(&document.recipe))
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
                        egui::RichText::new(tr("Pick a tree to shape"))
                            .size(theme::type_scale::TITLE)
                            .color(palette.text_strong),
                    );
                    ui.label(
                        egui::RichText::new(tr(
                            "Each picture is the tree as it starts. Open one to change its \
                             size, branches, bark and leaves.",
                        ))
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
        let held = ui.input(|input| input.pointer.any_down());
        let was_dragging = self.dragging;
        self.dragging = held && self.edit_start.is_some();
        if was_dragging && !self.dragging {
            // Another frame, for the app to start growing it.
            ui.ctx().request_repaint();
        }
        let busy = held || ui.ctx().memory(|memory| memory.focused().is_some());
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
            widgets::menu_button(ui, Some(icons::TREE), tr("Species"), |ui| {
                ui.set_width(4.0 * 104.0 + 3.0 * 8.0);
                egui::ScrollArea::vertical()
                    .max_height(520.0)
                    .show(ui, |ui| self.gallery.show(ui, Some(&open), 104.0, action));
                if action.is_some() {
                    ui.close();
                }
            });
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
                tr("New seed: another tree of the same recipe"),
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
                    tr("Reset"),
                    &palette,
                ))
                .tip(tr_args(
                    "Put every setting back to the {species}'s own (one undo step).",
                    &[("species", &species.name())],
                ))
                .clicked()
            {
                let name = self
                    .document
                    .as_ref()
                    .map(|d| d.recipe.name.clone())
                    .unwrap_or_default();
                let reset = self
                    .document
                    .as_ref()
                    .map_or_else(|| TreeRecipe::preset(species), TreeDocument::species_recipe);
                self.edit(|recipe| {
                    *recipe = reset;
                    recipe.name = name;
                });
            }
            if ui
                .add_enabled(
                    unsaved,
                    widgets::button(Role::Primary, Some(icons::FLOPPY_DISK), "Save", &palette),
                )
                .tip(tr(
                    "Write the recipe and its model into the project's assets/trees.",
                ))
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
                .tip(tr(
                    "Save these settings as a new kind of tree, so other trees keep theirs. \
                     Selected trees of this kind change to the new one.",
                ))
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
                .tip(tr("Insert a tree of this kind in front of the camera."))
                .clicked()
            {
                *action = Some(TreeAction::Insert);
            }
            if unsaved
                && ui
                    .add(widgets::button(Role::Ghost, None, "Revert", &palette))
                    .tip(tr("Put the recipe back as it was last saved."))
                    .clicked()
            {
                *action = Some(TreeAction::Revert);
            }
        });
        if let Some(typed) = &mut self.save_as {
            let mut close = false;
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("New kind's name:"));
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
                let mut text = tr_args(
                    "{height} units tall, {width} wide · {triangles} triangles",
                    &[
                        ("height", &format!("{:.0}", stats.size[1])),
                        ("width", &format!("{:.0}", stats.size[0].max(stats.size[2]))),
                        (
                            "triangles",
                            &thousands(stats.triangles.first().copied().unwrap_or(0)),
                        ),
                    ],
                );
                if !copies.is_empty() {
                    text.push_str(&tr_args(
                        " (farther: {copies})",
                        &[("copies", &(copies.join(", ")))],
                    ));
                }
                text.push_str(&tr_args(
                    " · grown in {millis} ms",
                    &[("millis", &stats.millis)],
                ));
                if self.waiting_for_drag() {
                    text.push_str(tr(" · let go to grow it"));
                } else if self.growing() {
                    text.push_str(tr(" · growing…"));
                }
                egui::RichText::new(text).color(palette.text_weak)
            }
            (None, None) => egui::RichText::new(tr("Growing…")).color(palette.text_weak),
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
                ui.label(egui::RichText::new(tr("Growing the tree…")).color(palette.text_weak));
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
        // What each setting's ↺ goes back to: its species' own, as Reset
        // puts the whole recipe back.
        let Some(start) = self.document.as_ref().map(TreeDocument::species_recipe) else {
            return;
        };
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
            widgets::section(icons::RULER, tr("Size and trunk"))
                .id_salt("tree size")
                .show(ui, |ui| size_and_trunk(ui, recipe, &start, reach));
            level_count = recipe.levels.len();
        }
        self.level = self.level.min(level_count.saturating_sub(1));
        let level = &mut self.level;
        let Some(document) = &mut self.document else {
            return;
        };
        let recipe = &mut document.recipe;
        widgets::section(icons::TREE_STRUCTURE, tr("Branches"))
            .id_salt("tree branches")
            .show(ui, |ui| branches(ui, recipe, level, &start));
        widgets::section(icons::TREE, tr("Bark"))
            .id_salt("tree bark")
            .show(ui, |ui| bark(ui, recipe, &start));
        widgets::section(icons::LEAF, tr("Leaves"))
            .id_salt("tree leaves")
            .show(ui, |ui| leaves(ui, recipe, &start));
        widgets::section(icons::GAUGE, tr("Detail"))
            .id_salt("tree detail")
            .default_open(false)
            .show(ui, |ui| detail(ui, recipe, &start));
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

/// A name in a form with ↺ after it while `value` isn't `start`, the
/// species' own value (Paul 2026-12-25: "for each setting ... a reset
/// option"); `shown` says on hover what it goes back to.
fn named<T: PartialEq + Clone>(
    ui: &mut egui::Ui,
    text: &str,
    hint: &str,
    value: &mut T,
    start: &T,
    shown: Option<String>,
) {
    widgets::name_with_reset(ui, text, value, start, shown.as_deref()).tip(hint);
}

/// How a number reads on hover, as "12 units" or "35%".
fn number_text(value: f64, suffix: &str) -> String {
    format!("{}{suffix}", numeric::trimmed(format!("{value:.3}")))
}

/// A number slider row in a form.
fn number(
    ui: &mut egui::Ui,
    text: &str,
    hint: &str,
    value: &mut f32,
    start: f32,
    range: std::ops::RangeInclusive<f32>,
    suffix: &str,
) {
    named(
        ui,
        text,
        hint,
        value,
        &start,
        Some(number_text(start.into(), suffix)),
    );
    numeric::slider(ui, text, value, range, suffix).tip(hint);
    ui.end_row();
}

/// A share from 0 to 1, shown as a percentage.
fn share(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut f32, start: f32) {
    let shown = number_text(f64::from(start) * 100.0, "%");
    named(ui, text, hint, value, &start, Some(shown));
    let mut percent = *value * 100.0;
    if numeric::slider(ui, text, &mut percent, 0.0..=100.0, "%")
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
    start: u32,
    range: std::ops::RangeInclusive<u32>,
) {
    named(ui, text, hint, value, &start, Some(start.to_string()));
    numeric::slider(ui, text, value, range, "").tip(hint);
    ui.end_row();
}

fn toggle(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut bool, start: bool) {
    let shown = if start { tr("On") } else { tr("Off") };
    named(ui, text, hint, value, &start, Some(shown.to_owned()));
    crate::widgets::toggle(ui, value).tip(hint);
    ui.end_row();
}

/// A linear colour picked as sRGB.
fn color(ui: &mut egui::Ui, text: &str, hint: &str, value: &mut [f32; 3], start: [f32; 3]) {
    named(ui, text, hint, value, &start, None);
    let mut srgb = value.map(egui::ecolor::gamma_u8_from_linear_f32);
    if color_palette::edit_srgb(ui, &mut srgb).tip(hint).changed() {
        *value = srgb.map(egui::ecolor::linear_f32_from_gamma_u8);
    }
    ui.end_row();
}

/// `reach` is how many times its trunk's length the whole tree stands.
fn size_and_trunk(ui: &mut egui::Ui, recipe: &mut TreeRecipe, start: &TreeRecipe, reach: f32) {
    group(
        ui,
        recipe,
        (
            icons::RULER,
            "",
            tr_key("How tall the tree is, how its trunk stands, and which tree of its kind it is."),
        ),
        |ui, recipe| {
            let height = Setting::new(
                icons::ARROWS_VERTICAL,
                tr_key("Height"),
                (tr_key("Short"), tr_key("Tall")),
                tr_key(
                    "How tall the whole tree stands. It scales as one, keeping its shape; leaves \
                 grow a little with it, so a big tree's crown stays full.",
                ),
            );
            // ↺ puts the species' height back, scaling the tree as one as
            // the slider does.
            let mut height_now = recipe.height();
            let start_height = start.height();
            let shown = number_text(f64::from(start_height * reach), " units");
            if height.named(ui, &mut height_now, &start_height, Some(shown)) {
                recipe.set_height(start_height);
            }
            let mut tall = recipe.height() * reach;
            let range = HEIGHT_RANGE.0 * reach..=HEIGHT_RANGE.1 * reach;
            let mut changed = false;
            height.control(ui, |ui| {
                let response = numeric::scrub_with(
                    ui,
                    "tall",
                    &mut tall,
                    &numeric::Scrub {
                        range: [*range.start(), *range.end()],
                        unit: "units",
                        default: None,
                        scale: numeric::Scale::Log,
                    },
                );
                changed = response.changed();
                response
            });
            if changed {
                recipe.set_height(tall / reach);
            }
            Setting::new(
                icons::CIRCLE,
                tr_key("Thickness"),
                (tr_key("Slim"), tr_key("Massive")),
                tr_key("The trunk's radius at the ground, before its flare."),
            )
            .number(
                ui,
                &mut recipe.trunk.radius,
                start.trunk.radius,
                0.05..=6.0,
                " units",
            );
            Setting::new(
                icons::ARROW_ELBOW_RIGHT_UP,
                tr_key("Lean"),
                (tr_key("Upright"), tr_key("Leaning")),
                tr_key("How far the trunk leans from upright, toward a random side."),
            )
            .number(
                ui,
                &mut recipe.trunk.lean,
                start.trunk.lean,
                0.0..=45.0,
                "°",
            );
            Setting::new(
                icons::SPARKLE,
                tr_key("Seed"),
                ("", ""),
                tr_key("Picks every random choice: another seed grows another tree of the same recipe."),
            )
            .name(ui);
            let mut seed = recipe.seed;
            if ui
                .add(egui::DragValue::new(&mut seed).range(0..=999_999))
                .changed()
            {
                recipe.seed = seed;
            }
            ui.end_row();
        },
        |ui, recipe| {
            let trunk = &mut recipe.trunk;
            Setting::new(
                icons::LINE_SEGMENTS,
                tr_key("Taper"),
                (tr_key("Pointed"), tr_key("Even")),
                tr_key("How thick the trunk still is at its tip, as a share of its base."),
            )
            .share(ui, &mut trunk.tip_radius, start.trunk.tip_radius);
            Setting::new(
                icons::WAVE_SINE,
                tr_key("Wander"),
                (tr_key("Straight"), tr_key("Wandering")),
                tr_key("How far the trunk bends from side to side as it grows."),
            )
            .number(
                ui,
                &mut trunk.wobble,
                start.trunk.wobble,
                0.0..=5.0,
                " units",
            );
            Setting::new(
                icons::ARROWS_OUT_LINE_HORIZONTAL,
                tr_key("Root flare"),
                (tr_key("None"), tr_key("Wide")),
                tr_key("How much wider the trunk spreads right at the ground."),
            )
            .number(ui, &mut trunk.flare, start.trunk.flare, 0.0..=2.0, "×");
            Setting::new(
                icons::SHAPES,
                tr_key("Buttresses"),
                (tr_key("Round"), tr_key("Ridged")),
                tr_key("How far the root ridges at the trunk's foot stand out."),
            )
            .number(
                ui,
                &mut trunk.buttress,
                start.trunk.buttress,
                0.0..=1.5,
                "×",
            );
            Setting::new(
                icons::DOTS_NINE,
                tr_key("Buttress count"),
                (tr_key("None"), tr_key("Many")),
                tr_key("How many root ridges go round the foot."),
            )
            .count(
                ui,
                &mut trunk.buttress_count,
                start.trunk.buttress_count,
                0..=12,
            );
            Setting::new(
                icons::KNIFE,
                tr_key("Snapped top"),
                ("", ""),
                tr_key("The trunk's top is snapped off into splinters, as a dead tree's."),
            )
            .toggle(ui, &mut trunk.broken, start.trunk.broken);
            Setting::new(
                icons::ARROW_FAT_UP,
                tr_key("Thickening"),
                (tr_key("None"), tr_key("Stout")),
                tr_key(
                    "How much each limb thickens to carry those beyond it, so the trunk widens \
                 under a big crown (the pipe model).",
                ),
            )
            .share(ui, &mut recipe.pipe, start.pipe);
        },
    );
}

fn branches(ui: &mut egui::Ui, recipe: &mut TreeRecipe, selected: &mut usize, start: &TreeRecipe) {
    responsive::toolbar(ui, |ui| {
        let grown = recipe.growth.grown();
        if widgets::chip(ui, tr("Natural growth"), grown)
            .tip(tr(
                "Limbs compete for room in the crown's shape, forking where there's space \
                 and shedding shoots in the shade, as a real tree grows. Every seed is its \
                 own tree.",
            ))
            .clicked()
        {
            recipe.growth.method = GrowthMethod::Grown;
        }
        if widgets::chip(ui, tr("Set by levels"), !grown)
            .tip(tr(
                "Limbs set out level by level at the angles and counts you give: regular, as trees \
                 saved before grown trees are.",
            ))
            .clicked()
        {
            recipe.growth.method = GrowthMethod::Levels;
        }
    });
    let palette = theme::palette(ui.ctx());
    ui.label(
        egui::RichText::new(if recipe.growth.grown() {
            "Limbs grow toward room in the crown, so every seed is its own tree."
        } else {
            "Limbs set out level by level, at the counts and angles below."
        })
        .size(theme::type_scale::SMALL)
        .color(palette.text_weak),
    );
    if recipe.growth.grown() {
        crown(ui, &mut recipe.growth, &start.growth);
        return;
    }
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
                tr("Add a finer level of branches on the last one"),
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
            && widgets::icon_button(ui, icons::MINUS, tr("Take off the finest level"), false)
                .clicked()
        {
            recipe.levels.pop();
        }
    });
    // An added level beyond the species' own has nothing to go back to.
    let start_level = start
        .levels
        .get(*selected)
        .or(recipe.levels.get(*selected))
        .cloned()
        .unwrap_or_default();
    let Some(level) = recipe.levels.get_mut(*selected) else {
        ui.label(
            egui::RichText::new(tr("No branches: a bare trunk. Add a level with +."))
                .color(palette.text_weak),
        );
        return;
    };
    responsive::form(ui, ("tree level form", *selected), |ui| {
        name(ui, tr("Name"), tr("What this level is called here."));
        ui.text_edit_singleline(&mut level.name);
        ui.end_row();
        count(
            ui,
            tr("Count"),
            tr("How many grow on each limb of the level below (or the trunk)."),
            &mut level.count,
            start_level.count,
            0..=80,
        );
        share(
            ui,
            tr("Start"),
            tr("Where along the limb below they start growing."),
            &mut level.start,
            start_level.start,
        );
        share(
            ui,
            tr("End"),
            tr("Where along the limb below they stop."),
            &mut level.end,
            start_level.end,
        );
        number(
            ui,
            tr("Angle"),
            tr("Degrees between a branch and the limb it grows from."),
            &mut level.angle,
            start_level.angle,
            0.0..=150.0,
            "°",
        );
        number(
            ui,
            tr("Angle spread"),
            tr("How much each branch's angle varies, give or take."),
            &mut level.angle_spread,
            start_level.angle_spread,
            0.0..=60.0,
            "°",
        );
        number(
            ui,
            tr("Length"),
            tr("A branch's length as a share of the limb it grows on."),
            &mut level.length,
            start_level.length,
            0.02..=2.5,
            "×",
        );
        crown_shape(ui, &mut level.length_along);
        share(
            ui,
            tr("Thickness"),
            tr("A branch's radius where it starts, as a share of the limb's there."),
            &mut level.radius,
            start_level.radius,
        );
        share(
            ui,
            tr("Taper"),
            tr("How thick a branch still is at its tip, as a share of its start."),
            &mut level.tip_radius,
            start_level.tip_radius,
        );
        number(
            ui,
            tr("Droop"),
            tr("How much branches bend down under their weight (weeping at 2 and more)."),
            &mut level.gravity,
            start_level.gravity,
            0.0..=4.0,
            "",
        );
        number(
            ui,
            tr("Reach up"),
            tr("How much branches bend up toward the light."),
            &mut level.upward,
            start_level.upward,
            0.0..=2.0,
            "",
        );
        share(
            ui,
            tr("Crookedness"),
            tr("How much branches wander as they grow."),
            &mut level.randomness,
            start_level.randomness,
        );
        count(
            ui,
            tr("Whorls"),
            tr(
                "Grows branches in this many rings round the limb, evenly spaced, as a \
             conifer's; 0 spreads them one by one.",
            ),
            &mut level.whorls,
            start_level.whorls,
            0..=40,
        );
        share(
            ui,
            tr("Crowding"),
            tr(
                "How much the whorls crowd closer together toward the tip, as at a \
             spruce's top: 0 evenly spaced.",
            ),
            &mut level.crowding,
            start_level.crowding,
        );
        share(
            ui,
            tr("Bare below"),
            tr("Branches below this place on their limb are dead stubs."),
            &mut level.bare_below,
            start_level.bare_below,
        );
        share(
            ui,
            tr("Snapped"),
            tr("The share of branches snapped off short."),
            &mut level.broken,
            start_level.broken,
        );
        toggle(
            ui,
            tr("Carry on at tip"),
            tr("One branch also grows on from each limb's tip, so none ends bare."),
            &mut level.terminal,
            start_level.terminal,
        );
        number(
            ui,
            tr("Turn"),
            tr(
                "Degrees each branch is turned round its limb from the last (137.5 spreads \
             them evenly).",
            ),
            &mut level.roll,
            start_level.roll,
            0.0..=360.0,
            "°",
        );
    });
}

/// What one setting is, for a row in the Tree Studio's forms: its icon
/// and name, what it does (on hover), and what the two ends of its slider
/// make of the tree, written under it.
struct Setting<'a> {
    icon: &'a str,
    name: &'a str,
    hint: &'a str,
    ends: (&'a str, &'a str),
}

impl<'a> Setting<'a> {
    const fn new(icon: &'a str, name: &'a str, ends: (&'a str, &'a str), hint: &'a str) -> Self {
        Self {
            icon,
            name,
            hint,
            ends,
        }
    }

    /// Its name with its icon, in the form's name column.
    fn name(&self, ui: &mut egui::Ui) {
        name(
            ui,
            &theme::with_icon(self.icon, tr(self.name)),
            tr(self.hint),
        );
    }

    /// `slider` with what its ends mean under it.
    fn control(&self, ui: &mut egui::Ui, slider: impl FnOnce(&mut egui::Ui) -> egui::Response) {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = slider(ui).tip(tr(self.hint)).rect.width();
            let (low, high) = self.ends;
            if low.is_empty() && high.is_empty() {
                return;
            }
            let palette = theme::palette(ui.ctx());
            let small = |text: &str| {
                egui::RichText::new(text)
                    .size(theme::type_scale::SMALL)
                    .color(palette.text_weak)
            };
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

    /// Its name with ↺ while `value` isn't `start`, the species' own.
    fn named<T: PartialEq + Clone>(
        &self,
        ui: &mut egui::Ui,
        value: &mut T,
        start: &T,
        shown: Option<String>,
    ) -> bool {
        let text = theme::with_icon(self.icon, tr(self.name));
        widgets::name_with_reset(ui, &text, value, start, shown.as_deref())
            .tip(tr(self.hint))
            .changed()
    }

    /// A number slider row.
    fn number(
        &self,
        ui: &mut egui::Ui,
        value: &mut f32,
        start: f32,
        range: std::ops::RangeInclusive<f32>,
        suffix: &str,
    ) {
        self.named(ui, value, &start, Some(number_text(start.into(), suffix)));
        self.control(ui, |ui| {
            numeric::slider(ui, self.name, value, range, suffix)
        });
    }

    /// A share from 0 to 1, shown as a percentage.
    fn share(&self, ui: &mut egui::Ui, value: &mut f32, start: f32) {
        let shown = number_text(f64::from(start) * 100.0, "%");
        self.named(ui, value, &start, Some(shown));
        let mut percent = *value * 100.0;
        let mut changed = false;
        self.control(ui, |ui| {
            let response = numeric::slider(ui, self.name, &mut percent, 0.0..=100.0, "%");
            changed = response.changed();
            response
        });
        if changed {
            *value = percent / 100.0;
        }
    }

    /// A whole number.
    fn count(
        &self,
        ui: &mut egui::Ui,
        value: &mut u32,
        start: u32,
        range: std::ops::RangeInclusive<u32>,
    ) {
        self.named(ui, value, &start, Some(start.to_string()));
        self.control(ui, |ui| numeric::slider(ui, self.name, value, range, ""));
    }

    /// On or off (its ends unused).
    fn toggle(&self, ui: &mut egui::Ui, value: &mut bool, start: bool) {
        let shown = if start { tr("On") } else { tr("Off") };
        self.named(ui, value, &start, Some(shown.to_owned()));
        crate::widgets::toggle(ui, value).tip(tr(self.hint));
        ui.end_row();
    }
}

/// One group of a grown tree's settings: a heading with its icon, a line
/// on what the group is for, the settings that matter most, and the rest
/// folded under "More".
fn group<T>(
    ui: &mut egui::Ui,
    data: &mut T,
    (icon, title, about): (&str, &str, &str),
    main: impl FnOnce(&mut egui::Ui, &mut T),
    more: impl FnOnce(&mut egui::Ui, &mut T),
) {
    let palette = theme::palette(ui.ctx());
    ui.add_space(6.0);
    // (no heading of its own when it's all its section has)
    if !title.is_empty() {
        ui.label(
            egui::RichText::new(theme::with_icon(icon, tr(title)))
                .family(theme::medium_family())
                .color(palette.text_secondary),
        );
    }
    ui.label(
        egui::RichText::new(tr(about))
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
    );
    ui.add_space(2.0);
    // Sliders as wide as the panel lets them (Height's 1 to 120 units in
    // 100 points was a unit or more a pixel).
    let wide = responsive::form_slider_width(ui.available_width());
    if wide > ui.spacing().slider_width {
        ui.spacing_mut().slider_width = wide;
    }
    responsive::form(ui, ("tree group", about), |ui| main(ui, data));
    egui::CollapsingHeader::new(
        egui::RichText::new(tr("More"))
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
    )
    .id_salt(("tree group more", about))
    .default_open(false)
    .show(ui, |ui| {
        responsive::form(ui, ("tree group more form", about), |ui| more(ui, data));
    });
}

/// A grown tree's crown and how its limbs compete for it, in four groups:
/// the crown's shape, how the trunk parts into its main limbs, how each
/// limb grows, and its twigs.
fn crown(ui: &mut egui::Ui, growth: &mut Growth, start: &Growth) {
    group(
        ui,
        growth,
        (
            icons::TREE,
            tr_key("Crown shape"),
            tr_key("The outline the limbs grow to fill."),
        ),
        |ui, growth| {
            Setting::new(
                icons::ARROWS_VERTICAL,
                tr_key("Crown starts"),
                (tr_key("Low"), tr_key("High")),
                tr_key("How far up the trunk the crown starts: bare trunk below it."),
            )
            .share(ui, &mut growth.crown_base, start.crown_base);
            Setting::new(
                icons::ARROWS_HORIZONTAL,
                tr_key("Crown width"),
                (tr_key("Narrow"), tr_key("Broad")),
                tr_key("The crown's widest half-width, as a share of the tree's height."),
            )
            .number(
                ui,
                &mut growth.crown_width,
                start.crown_width,
                0.05..=1.0,
                "",
            );
            Setting::new(
                icons::SHAPES,
                tr_key("Widest at"),
                (tr_key("Cone"), tr_key("Vase")),
                tr_key(
                    "Where the crown is widest, from its bottom to its top: low for a cone, high \
                 for a vase.",
                ),
            )
            .share(ui, &mut growth.widest, start.widest);
            Setting::new(
                icons::CIRCLE,
                tr_key("Fullness"),
                (tr_key("Pointed"), tr_key("Boxy")),
                tr_key(
                    "How full the outline is: 1 a pointed diamond, 2 an oval, 4 a boxy dome or \
                 column.",
                ),
            )
            .number(ui, &mut growth.fullness, start.fullness, 1.0..=4.0, "");
        },
        |ui, growth| {
            Setting::new(
                icons::CLOUD,
                tr_key("Lobes"),
                (tr_key("Smooth"), tr_key("Lumpy")),
                tr_key("How lumpy the outline is: 0 a smooth shape, more for boughs standing out of it."),
            )
            .share(ui, &mut growth.lobes, start.lobes);
            Setting::new(
                icons::DOTS_NINE,
                tr_key("Gaps"),
                (tr_key("Closed"), tr_key("Open")),
                tr_key("How much of the crown is left as open sky between the limbs."),
            )
            .share(ui, &mut growth.gaps, start.gaps);
            Setting::new(
                icons::STACK,
                tr_key("Tiers"),
                (tr_key("Even"), tr_key("Plates")),
                tr_key(
                    "Grows the crown in this many flat tiers up the trunk with open air between, \
                 as a conifer's whorls of boughs: Droop sags them, Reach up turns their ends up \
                 and Lobes makes them uneven. 0 fills the crown evenly.",
                ),
            )
            .count(ui, &mut growth.tiers, start.tiers, 0..=24);
            Setting::new(
                icons::SHUFFLE,
                tr_key("Seed variety"),
                (tr_key("Alike"), tr_key("Varied")),
                tr_key(
                    "How much each seed's tree differs in build: trunk length, crown width, where \
                 the crown starts and how far it leans. 0 keeps every seed to the same build.",
                ),
            )
            .share(ui, &mut growth.variety, start.variety);
        },
    );
    group(
        ui,
        growth,
        (
            icons::GIT_FORK,
            tr_key("Trunk and main limbs"),
            tr_key("How the trunk parts into the limbs that carry the crown."),
        ),
        |ui, growth| {
            Setting::new(
                icons::GIT_FORK,
                tr_key("Main limbs"),
                (tr_key("Anywhere"), tr_key("Many")),
                tr_key(
                    "How many great limbs leave the trunk (one more or fewer, tree by tree), its \
                 top forking in two or three, as an oak's or a maple's. 0 lets limbs grow \
                 from anywhere on the trunk in the crown, as a conifer's.",
                ),
            )
            .count(ui, &mut growth.scaffolds, start.scaffolds, 0..=12);
            Setting::new(
                icons::ARROW_FAT_UP,
                tr_key("Leader"),
                (tr_key("Spreading"), tr_key("Spire")),
                tr_key(
                    "How far up through the crown the trunk carries on as one stem: none for an \
                 oak's spreading forks, all the way for a spire.",
                ),
            )
            .share(ui, &mut growth.leader, start.leader);
        },
        |ui, growth| {
            Setting::new(
                icons::KNIFE,
                tr_key("Dead stubs"),
                (tr_key("None"), tr_key("Many")),
                tr_key(
                    "How many stumps of lost limbs are left on the bare trunk under the crown: \
                 short and stout on a broadleaf, a conifer's thin dead boughs.",
                ),
            )
            .count(ui, &mut growth.stubs, start.stubs, 0..=24);
            Setting::new(
                icons::PLANT,
                tr_key("Side shoots for"),
                (tr_key("Always"), tr_key("Long")),
                tr_key(
                    "How many growth steps a shoot keeps putting out side shoots: a few, and limbs \
                 fork on out near their ends; 0, and old limbs sprout shoots deep in the crown \
                 as long as there's room.",
                ),
            )
            .count(ui, &mut growth.sprouting, start.sprouting, 0..=30);
        },
    );
    group(
        ui,
        growth,
        (
            icons::WAVE_SINE,
            tr_key("Limbs"),
            tr_key("How each limb grows: its bends, how it hangs and how fast it thins."),
        ),
        |ui, growth| {
            Setting::new(
                icons::SCRIBBLE_LOOP,
                tr_key("Crookedness"),
                (tr_key("Smooth"), tr_key("Gnarled")),
                tr_key(
                    "How crooked the limbs are: each runs straight a while, then turns at an \
                 elbow, as an old oak's.",
                ),
            )
            .share(ui, &mut growth.crooked, start.crooked);
            Setting::new(
                icons::ARROW_BEND_RIGHT_DOWN,
                tr_key("Droop"),
                (tr_key("Upright"), tr_key("Weeping")),
                tr_key("How much the outer limbs hang, as a weeping tree's do."),
            )
            .number(ui, &mut growth.droop, start.droop, 0.0..=1.5, "");
            Setting::new(
                icons::LINE_SEGMENTS,
                tr_key("Limb thickness"),
                (tr_key("Stout"), tr_key("Slender")),
                tr_key(
                    "How quickly limbs thin at each fork: 2 keeps them stout out to the twigs, 3 \
                 thins them fast.",
                ),
            )
            .number(ui, &mut growth.exponent, start.exponent, 1.8..=3.2, "");
        },
        |ui, growth| {
            Setting::new(
                icons::SUN,
                tr_key("Reach up"),
                (tr_key("Level"), tr_key("Skyward")),
                tr_key("How much shoots turn up toward the light."),
            )
            .number(ui, &mut growth.up, start.up, 0.0..=1.5, "");
            Setting::new(
                icons::PATH,
                tr_key("Straightness"),
                (tr_key("Winding"), tr_key("Straight")),
                tr_key("How much a shoot keeps its own way instead of turning toward open room."),
            )
            .number(
                ui,
                &mut growth.straightness,
                start.straightness,
                0.0..=1.5,
                "",
            );
            Setting::new(
                icons::SCISSORS,
                tr_key("Self-pruning"),
                (tr_key("Bushy"), tr_key("Clean")),
                tr_key(
                    "How many small shoots deep in the crown's shade are shed, leaving the big \
                 limbs clean.",
                ),
            )
            .share(ui, &mut growth.prune, start.prune);
            Setting::new(
                icons::SPARKLE,
                tr_key("Density"),
                (tr_key("Sparse"), tr_key("Dense")),
                tr_key(
                    "How many buds the limbs grow toward: more make a denser crown of finer limbs.",
                ),
            )
            .count(ui, &mut growth.buds, start.buds, 200..=8000);
        },
    );
    group(
        ui,
        growth,
        (
            icons::PLANT,
            tr_key("Twigs"),
            tr_key("Fine twigs along the outer shoots, where the leaves grow."),
        ),
        |ui, growth| {
            Setting::new(
                icons::PLANT,
                tr_key("Twigs"),
                (tr_key("None"), tr_key("Bushy")),
                tr_key("Fine twigs along the outer shoots, per unit of their length."),
            )
            .number(ui, &mut growth.twigs, start.twigs, 0.0..=5.0, "");
            Setting::new(
                icons::RULER,
                tr_key("Twig length"),
                (tr_key("Short"), tr_key("Long")),
                tr_key("How long each twig is."),
            )
            .number(
                ui,
                &mut growth.twig_length,
                start.twig_length,
                0.1..=6.0,
                " units",
            );
        },
        |ui, growth| {
            Setting::new(
                icons::ARROW_BEND_RIGHT_DOWN,
                tr_key("Twig droop"),
                (tr_key("Stiff"), tr_key("Whips")),
                tr_key("How far the twigs hang: high for a willow's whips."),
            )
            .number(ui, &mut growth.twig_droop, start.twig_droop, 0.0..=2.5, "");
        },
    );
}

/// A level's length along its parent as three values, low, middle and
/// high: longer low makes a cone, longer in the middle a dome.
fn crown_shape(ui: &mut egui::Ui, curve: &mut Curve) {
    name(
        ui,
        tr("Crown shape"),
        tr(
            "Branch length at the bottom, middle and top of the limb they grow on: longest at \
         the bottom makes a cone, in the middle a dome, at the top a vase.",
        ),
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

fn bark(ui: &mut egui::Ui, recipe: &mut TreeRecipe, start: &TreeRecipe) {
    let bark = &mut recipe.bark;
    responsive::form(ui, "tree bark form", |ui| {
        name(ui, tr("Look"), tr("The bark's picture and relief."));
        let current = BarkLook::of(bark);
        let shown = current.map_or(tr("Project's own"), |i| BARK_LOOKS[i].name);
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
            tr("Color"),
            tr("Tints the bark's picture (white leaves it as it is)."),
            &mut bark.color,
            start.bark.color,
        );
        number(
            ui,
            tr("Tiling around"),
            tr("Units one copy of the picture covers around a limb."),
            &mut bark.uv_tile[0],
            start.bark.uv_tile[0],
            0.25..=20.0,
            " units",
        );
        number(
            ui,
            tr("Tiling along"),
            tr("Units one copy of the picture covers along a limb."),
            &mut bark.uv_tile[1],
            start.bark.uv_tile[1],
            0.25..=40.0,
            " units",
        );
        number(
            ui,
            tr("Twist"),
            tr("Degrees the bark's grain spirals round a limb per unit."),
            &mut bark.twist,
            start.bark.twist,
            -10.0..=10.0,
            "°",
        );
        share(
            ui,
            tr("Weathering"),
            tr("How gray and stripped the bark is on the highest, thinnest limbs."),
            &mut bark.weathering,
            start.bark.weathering,
        );
        share(
            ui,
            tr("Roughness"),
            tr("How matte the bark is."),
            &mut bark.roughness,
            start.bark.roughness,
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

fn leaves(ui: &mut egui::Ui, recipe: &mut TreeRecipe, start: &TreeRecipe) {
    let palette = theme::palette(ui.ctx());
    let leaves = &mut recipe.leaves;
    ui.checkbox(&mut leaves.enabled, tr("Leaves"))
        .tip(tr("Off: a bare tree, as in winter or a dead one."));
    if !leaves.enabled {
        return;
    }
    let current = LeafLook::of(leaves);
    let paintable = current.is_some_and(|i| LEAF_LOOKS[i].paintable);
    responsive::form(ui, "tree leaves form", |ui| {
        name(
            ui,
            tr("Look"),
            tr(
                "The leaves' picture: twigs of broad leaves or needles at their real size, \
             or plain blades.",
            ),
        );
        let shown = current.map_or(tr("Project's own"), |i| LEAF_LOOKS[i].name);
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
            tr("Color"),
            if paintable {
                tr("The leaves' color.")
            } else {
                tr(
                    "Tints the leaves' picture. Pick a look that takes any color, or a \
                 season below, to set any color.",
                )
            },
            &mut leaves.color,
            start.leaves.color,
        );
        name(
            ui,
            tr("Season"),
            tr("Sets the leaves' color, picking a look that takes any color."),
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
    });
    leaf_groups(ui, leaves, start);
    if !paintable && current.is_some() {
        ui.label(
            egui::RichText::new(tr(
                "This look's picture has its own color, which Color tints. Seasons switch to \
                 a look that takes any color.",
            ))
            .size(theme::type_scale::SMALL)
            .color(palette.text_weak),
        );
    }
}

/// The leaves' clusters, and how they fill the crown, in two groups.
fn leaf_groups(
    ui: &mut egui::Ui,
    leaves: &mut axcenity_procedural::tree::Leaves,
    start: &TreeRecipe,
) {
    group(
        ui,
        leaves,
        (
            icons::LEAF,
            tr_key("Leaf clusters"),
            tr_key("How big the leafy twigs are, how many grow, and how each cluster is shaped."),
        ),
        |ui, leaves| {
            Setting::new(
                icons::RULER,
                tr_key("Twig size"),
                (tr_key("Small"), tr_key("Large")),
                tr_key("How long each leafy twig is (its leaves keep their real size within it)."),
            )
            .number(
                ui,
                &mut leaves.size,
                start.leaves.size,
                0.05..=4.0,
                " units",
            );
            Setting::new(
                icons::SPARKLE,
                tr_key("Density"),
                (tr_key("Sparse"), tr_key("Dense")),
                tr_key("Clusters of leafy twigs per place on a branch, on average."),
            )
            .number(
                ui,
                &mut leaves.clusters,
                start.leaves.clusters,
                0.0..=12.0,
                "",
            );
            Setting::new(
                icons::DOTS_NINE,
                tr_key("Per cluster"),
                (tr_key("One"), tr_key("Many")),
                tr_key("Leafy twigs in each cluster, fanned round its stalk."),
            )
            .count(
                ui,
                &mut leaves.per_cluster,
                start.leaves.per_cluster,
                1..=16,
            );
        },
        |ui, leaves| {
            Setting::new(
                icons::SHAPES,
                tr_key("Size variation"),
                (tr_key("Even"), tr_key("Varied")),
                tr_key("How much twigs' sizes vary, give or take."),
            )
            .share(ui, &mut leaves.size_jitter, start.leaves.size_jitter);
            Setting::new(
                icons::ARROWS_HORIZONTAL,
                tr_key("Width"),
                (tr_key("Slim"), tr_key("Wide")),
                tr_key("A twig's width as a share of its length."),
            )
            .share(ui, &mut leaves.width, start.leaves.width);
            Setting::new(
                icons::ARROWS_OUT_SIMPLE,
                tr_key("Spread"),
                (tr_key("Tight"), tr_key("Fanned")),
                tr_key("Degrees each twig leans out from its cluster's stalk."),
            )
            .number(
                ui,
                &mut leaves.spread,
                start.leaves.spread,
                0.0..=120.0,
                "°",
            );
            Setting::new(
                icons::ARROW_BEND_RIGHT_DOWN,
                tr_key("Hang"),
                (tr_key("Stiff"), tr_key("Hanging")),
                tr_key("How far a twig's tip hangs down, as a share of its length."),
            )
            .share(ui, &mut leaves.droop, start.leaves.droop);
            Setting::new(
                icons::CIRCLE_HALF,
                tr_key("Fold"),
                (tr_key("Flat"), tr_key("Folded")),
                tr_key("How far a twig's sides fold up along its middle."),
            )
            .share(ui, &mut leaves.fold, start.leaves.fold);
            Setting::new(
                icons::SUN,
                tr_key("Face out"),
                (tr_key("Any way"), tr_key("Outward")),
                tr_key("How far each cluster turns to face out of the crown."),
            )
            .share(ui, &mut leaves.face_out, start.leaves.face_out);
        },
    );
    group(
        ui,
        leaves,
        (
            icons::TREE,
            tr_key("Through the crown"),
            tr_key("Where leaves grow in the crown, and how light and wind move them."),
        ),
        |ui, leaves| {
            Setting::new(
                icons::DOTS_NINE,
                tr_key("Gaps"),
                (tr_key("Full"), tr_key("Airy")),
                tr_key("How much of the crown's inside is left as air pockets."),
            )
            .share(ui, &mut leaves.pockets, start.leaves.pockets);
            Setting::new(
                icons::WAVES,
                tr_key("Flutter"),
                (tr_key("Still"), tr_key("Shivering")),
                tr_key("How far each leaf shivers in the wind."),
            )
            .number(
                ui,
                &mut leaves.flutter,
                start.leaves.flutter,
                0.0..=0.5,
                " units",
            );
            Setting::new(
                icons::TREE_EVERGREEN,
                tr_key("Evergreen"),
                ("", ""),
                tr_key(
                    "Keeps its leaves all year: Lighting's Season neither turns nor drops them. \
                 Needles always do.",
                ),
            )
            .toggle(ui, &mut leaves.evergreen, start.leaves.evergreen);
        },
        |ui, leaves| {
            Setting::new(
                icons::PLANT,
                tr_key("Start along twigs"),
                (tr_key("At the base"), tr_key("At the tips")),
                tr_key("Where leaves start along the finest twigs."),
            )
            .share(ui, &mut leaves.twig_start, start.leaves.twig_start);
            Setting::new(
                icons::SCISSORS,
                tr_key("Shade thinning"),
                (tr_key("Keeps all"), tr_key("Thinned")),
                tr_key("How many clusters deep in the crown's own shade are left out."),
            )
            .share(ui, &mut leaves.shade_thinning, start.leaves.shade_thinning);
            Setting::new(
                icons::LIGHTBULB,
                tr_key("Translucency"),
                (tr_key("Opaque"), tr_key("Glowing")),
                tr_key("How much light passes through a leaf from behind."),
            )
            .share(ui, &mut leaves.translucency, start.leaves.translucency);
            Setting::new(
                icons::GRADIENT,
                tr_key("Soft shading"),
                (tr_key("Crisp"), tr_key("Soft")),
                tr_key(
                    "How far each card's light follows the whole crown's rounded shape instead of \
                 its own face: softens a dense crown's light and shade.",
                ),
            )
            .share(ui, &mut leaves.soft_normals, start.leaves.soft_normals);
        },
    );
}

/// Makes the leaves `color`, switching to the paintable look of their kind
/// (needles stay needles, small leaves small, a willow's narrow) when theirs
/// has its own colour.
pub fn paint_leaves(leaves: &mut axcenity_procedural::tree::Leaves, color: [f32; 3]) {
    let current = LeafLook::of(leaves);
    let paintable = current.is_some_and(|i| LEAF_LOOKS[i].paintable);
    if !paintable {
        let wanted = if leaves.texture.contains("needles_pine_long") {
            "Long pine needles (any color)"
        } else if leaves.texture.contains("needles_pine") {
            "Pine needles (any color)"
        } else if leaves.texture.contains("needles") {
            "Needles (any color)"
        } else if leaves.texture.contains("willow_sprays") {
            "Narrow (any color)"
        } else if leaves.texture.contains("oak_shoots") {
            "Oak (any color)"
        } else if leaves.texture.contains("birch_shoots") {
            "Birch (any color)"
        } else if leaves.texture.contains("maple_sprays") {
            "Maple (any color)"
        } else if leaves.texture.contains("shrub_shoots") {
            "Shrub shoots (any color)"
        } else if leaves.texture.contains("small_sprays") {
            "Small (any color)"
        } else {
            "Broad (any color)"
        };
        if let Some(look) = LEAF_LOOKS.iter().find(|look| look.name == wanted) {
            look.apply(leaves);
        }
    }
    leaves.color = color;
}

fn detail(ui: &mut egui::Ui, recipe: &mut TreeRecipe, start: &TreeRecipe) {
    let mesh = &mut recipe.mesh;
    responsive::form(ui, "tree detail form", |ui| {
        count(
            ui,
            tr("Triangles"),
            tr(
                "The most the nearest copy may have: the thinnest limbs are left out until it \
             fits. Farther copies have their own budgets.",
            ),
            &mut mesh.triangles,
            start.mesh.triangles,
            2_000..=200_000,
        );
        number(
            ui,
            tr("Ring spacing"),
            tr("Units between the rings along a limb: smaller is smoother and heavier."),
            &mut mesh.segment_length,
            start.mesh.segment_length,
            0.2..=4.0,
            " units",
        );
        number(
            ui,
            tr("Thinnest limb"),
            tr("Limbs thinner than this aren't made, nor anything on them."),
            &mut mesh.min_radius,
            start.mesh.min_radius,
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
        // (its own shoots, which take any colour too, since 2026-12-29)
        assert_eq!(LEAF_LOOKS[look].name, "Oak (any color)");
        assert_eq!(oak.leaves.color, [0.6, 0.16, 0.02]);
        let mut pine = TreeRecipe::preset(Preset::Pine);
        paint_leaves(&mut pine.leaves, [0.1, 0.2, 0.1]);
        let look = LeafLook::of(&pine.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Pine needles (any color)");
        let mut spruce = TreeRecipe::preset(Preset::Spruce);
        paint_leaves(&mut spruce.leaves, [0.1, 0.2, 0.1]);
        let look = LeafLook::of(&spruce.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Needles (any color)");
        let mut birch = TreeRecipe::preset(Preset::Birch);
        paint_leaves(&mut birch.leaves, [0.08, 0.11, 0.06]);
        let look = LeafLook::of(&birch.leaves).unwrap();
        assert_eq!(LEAF_LOOKS[look].name, "Birch (any color)");
    }

    #[test]
    fn a_grown_trees_branches_come_in_groups_with_icons_and_what_their_ends_do() {
        let mut recipe = TreeRecipe::preset(Preset::Oak);
        let start = TreeRecipe::preset(Preset::Oak);
        let size = egui::vec2(300.0, 900.0);
        let mut draw = |ui: &mut egui::Ui| {
            let palette = theme::palette(ui.ctx());
            let frame = egui::Frame::new()
                .fill(palette.panel)
                .inner_margin(egui::Margin::symmetric(8, 6));
            egui::CentralPanel::default().frame(frame).show(ui, |ui| {
                branches(ui, &mut recipe, &mut 0, &start);
            });
        };
        let ctx = theme::test_context();
        let mut shown = String::new();
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            shown = format!("{:?}", theme::run(&ctx, input, |ui| draw(ui)).shapes);
        }
        // Each group's heading with its icon, and what the ends of a
        // slider make of the tree; the rarely used settings are folded.
        for text in [
            theme::with_icon(icons::TREE, "Crown shape"),
            theme::with_icon(icons::GIT_FORK, "Main limbs"),
            theme::with_icon(icons::SCRIBBLE_LOOP, "Crookedness"),
            "Smooth".to_owned(),
            "Gnarled".to_owned(),
            "Weeping".to_owned(),
        ] {
            assert!(shown.contains(&format!("{text:?}")), "{text} isn't drawn");
        }
        assert!(
            !shown.contains("Self-pruning"),
            "advanced settings aren't folded"
        );
        if let Some(folder) = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from) {
            crate::snapshot::snapshot(
                &folder.join("tree-studio-branches.png"),
                size,
                vec![Vec::new(); 3],
                &mut draw,
            );
        }
    }

    /// Paul 2026-12-25 ("for each setting ... a reset option"): a setting
    /// changed from its species' own shows ↺ after its name, and a click
    /// puts the species' value back.
    #[test]
    fn a_changed_tree_setting_resets_to_its_species_value() {
        let start = TreeRecipe::preset(Preset::Oak);
        let mut recipe = start.clone();
        recipe.trunk.lean = start.trunk.lean + 10.0;
        let ctx = theme::test_context();
        let frame = |recipe: &mut TreeRecipe, events: Vec<egui::Event>| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(300.0, 900.0),
                )),
                events,
                ..Default::default()
            };
            let output = theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default()
                    .show(ui, |ui| size_and_trunk(ui, recipe, &start, 1.0));
            });
            fn walk(shape: &egui::Shape, found: &mut Vec<egui::Rect>) {
                match shape {
                    egui::Shape::Text(text)
                        if text.galley.text() == icons::ARROW_COUNTER_CLOCKWISE =>
                    {
                        found.push(text.galley.rect.translate(text.pos.to_vec2()));
                    }
                    egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, found)),
                    _ => {}
                }
            }
            let mut found = Vec::new();
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut found);
            }
            found
        };
        frame(&mut recipe, Vec::new());
        let resets = frame(&mut recipe, Vec::new());
        assert_eq!(resets.len(), 1, "only Lean changed");
        let at = resets[0].center();
        let press = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(
            &mut recipe,
            vec![egui::Event::PointerMoved(at), press(true)],
        );
        frame(&mut recipe, vec![press(false)]);
        assert_eq!(recipe, start);
        assert!(frame(&mut recipe, Vec::new()).is_empty());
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

    #[test]
    fn a_dragged_setting_grows_the_tree_once_when_its_let_go() {
        let mut studio = TreeStudio::default();
        let recipe = TreeRecipe::preset(Preset::Oak);
        studio.open(TreeDocument::new(
            "assets/trees/Oak.axtree".to_owned(),
            recipe.clone(),
        ));
        studio.shown = Some(recipe);
        assert!(
            studio.needs_growing().is_none(),
            "the tree shown is the recipe's"
        );
        let ctx = theme::test_context();
        let at = egui::pos2(40.0, 40.0);
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let frame = |studio: &mut TreeStudio, events: Vec<egui::Event>, widen: f32| {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            theme::run(&ctx, input, |ui| {
                let before = studio.document.as_ref().map(|d| d.recipe.clone());
                if let Some(document) = &mut studio.document {
                    document.recipe.growth.crown_width += widen;
                }
                studio.note_edit(ui, before);
            });
        };
        // Pressed, and dragged over a few frames: the crown widens, but no
        // tree is grown for each step of the drag.
        frame(
            &mut studio,
            vec![egui::Event::PointerMoved(at), button(true)],
            0.02,
        );
        for _ in 0..3 {
            frame(&mut studio, Vec::new(), 0.02);
            assert!(studio.waiting_for_drag());
            assert!(studio.needs_growing().is_none(), "grown mid-drag");
        }
        // Let go: grown once, from where the drag ended, one undo step.
        frame(&mut studio, vec![button(false)], 0.0);
        frame(&mut studio, Vec::new(), 0.0);
        assert!(!studio.waiting_for_drag());
        let grow = studio.needs_growing().expect("grown when let go").clone();
        assert!(
            (grow.growth.crown_width - TreeRecipe::preset(Preset::Oak).growth.crown_width - 0.08)
                .abs()
                < 1e-4
        );
        assert!(studio.undo() && !studio.undo());
    }
}
