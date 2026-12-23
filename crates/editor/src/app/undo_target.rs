//! What Ctrl+Z, Ctrl+Y and Edit ▸ Undo act on (production readiness P3.1,
//! engineering audit EA03-1).
//!
//! The world keeps one undo history, and some tabs keep their own: each
//! block script, each UI Event Graph, and the Behavior Tree, Dialogue, Data
//! Table, Material, Model Studio and Tree Studio documents. The one used
//! is the **tab in use**: the tab last clicked, in the window with the
//! keyboard (egui_dock's focused leaf). Every other tab, such as the Scene,
//! the Explorer and Properties, is the world's. So pressing Ctrl+Z after a
//! material edit undoes the material even with the mouse over the
//! Explorer, and the Edit menu says so ("Undo Material edit") and lists the
//! material's steps in Undo History.
//!
//! Some of a tab's actions change the world, such as a Dialogue tab's
//! "Use on the Farmer's prompt" or a Model Studio save: those steps go into
//! the world's history, noted with the tab they were made from and how
//! many steps of its own it had then ([`WorldStepOrigin`]). In that tab,
//! Ctrl+Z takes its own steps and those world steps in the order they were
//! made, as one history. Otherwise a tab with an undo of its own never
//! hands Ctrl+Z on to the world: with nothing left of its own, that would
//! change the world out of sight. Only before any tab has been clicked does
//! the mouse decide, as it did before.

use super::studios::StudioId;
use super::*;
use axcenity_locale::tr;

/// The undo history that Ctrl+Z, Ctrl+Y and Edit ▸ Undo act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UndoTarget {
    /// The world's history (`history.rs`).
    World,
    /// A studio's open document.
    Studio(StudioId),
    /// The block script at this path.
    Blocks(String),
    /// The UI Designer's Event Graph for the ScreenGui it shows.
    EventGraph,
}

/// The tab a world step was made from, and how many steps of its own that
/// tab had then, so its Ctrl+Z can take the step back in turn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WorldStepOrigin {
    target: UndoTarget,
    own: usize,
}

/// A world step's label, and the tab's own step count when it was made.
type WorldStep = (String, usize);

/// What an undo history holds: its steps' names, those Undo can undo
/// newest first, then those Redo can redo, the next first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct UndoSteps {
    pub(crate) undo: Vec<String>,
    pub(crate) redo: Vec<String>,
}

impl UndoSteps {
    fn named(name: &str, (undo, redo): (usize, usize)) -> Self {
        Self {
            undo: vec![name.to_owned(); undo],
            redo: vec![name.to_owned(); redo],
        }
    }
}

impl EditorApp {
    /// The tab in use: the active tab of the focused leaf of the window
    /// with the keyboard. `None` before any tab has been clicked.
    pub(crate) fn tab_in_use(&self) -> Option<Pane> {
        let in_window = self.window_focus.and_then(|(id, pane)| {
            self.layout
                .windows
                .iter()
                .any(|window| window.id == id)
                .then_some(pane)
        });
        match in_window {
            Some(pane) => pane,
            None => focused_tab(&self.layout.dock),
        }
    }

    /// Which undo history Ctrl+Z acts on now (see the module docs).
    pub(crate) fn undo_target(&self) -> UndoTarget {
        match self.tab_in_use() {
            Some(pane) => self.target_of(pane),
            None => self.target_under_pointer(),
        }
    }

    /// The name of the history Ctrl+Z acts on now, as the menu bar's undo
    /// chip and Edit ▸ Undo show it (ease-of-use M6): "Scene" for the
    /// world's, the tab's name for a studio's ("Material", "Tree Studio"),
    /// a block script's file name, or "Event Graph".
    pub(crate) fn undo_target_name(&self) -> String {
        let scene = || tr("Scene").to_owned();
        match self.undo_target() {
            UndoTarget::World => scene(),
            UndoTarget::Studio(id) => self
                .studios()
                .into_iter()
                .find(|studio| studio.id() == id)
                .and_then(|studio| studio.undo_pane())
                .map_or_else(scene, |pane| pane.label().to_owned()),
            UndoTarget::Blocks(path) => path.rsplit('/').next().unwrap_or(&path).to_owned(),
            UndoTarget::EventGraph => tr("Event Graph").to_owned(),
        }
    }

    fn target_of(&self, pane: Pane) -> UndoTarget {
        if let Pane::Script(id) = pane {
            return match self.tabs.path_of(id) {
                Some(path) if axcenity_project::is_block_script(path) => {
                    UndoTarget::Blocks(path.to_owned())
                }
                _ => UndoTarget::World,
            };
        }
        if pane == Pane::UiDesigner && self.ui_designer.event_graph_shown() {
            return UndoTarget::EventGraph;
        }
        self.studios()
            .into_iter()
            .find(|studio| studio.undo_pane() == Some(pane))
            .map_or(UndoTarget::World, |studio| UndoTarget::Studio(studio.id()))
    }

    /// Before any tab has been clicked: the tab under the mouse, as undo
    /// went before P3.1.
    fn target_under_pointer(&self) -> UndoTarget {
        if let Some(path) = &self.block_tab_pointer {
            return UndoTarget::Blocks(path.clone());
        }
        if self.ui_designer.graph_has_pointer() {
            return UndoTarget::EventGraph;
        }
        self.studios()
            .into_iter()
            .find(|studio| studio.undo_pane().is_some() && studio.has_pointer())
            .map_or(UndoTarget::World, |studio| UndoTarget::Studio(studio.id()))
    }

    /// The steps of the history Ctrl+Z acts on, for Edit ▸ Undo, Redo and
    /// Undo History: a tab's own steps with the world steps made from it,
    /// in the order Ctrl+Z (and Ctrl+Y) takes them.
    pub(crate) fn undo_steps(&self) -> UndoSteps {
        let target = self.undo_target();
        let own = self.own_steps(&target);
        if target == UndoTarget::World {
            return own;
        }
        let (world_undo, world_redo) = self.world_steps_from(&target);
        let mut steps = UndoSteps::default();
        let now = own.undo.len();
        // Undo: from the tab's count down, each world step made at that
        // count comes before the tab's own step under it.
        let mut count = now;
        let mut world = world_undo.into_iter().peekable();
        let mut mine = own.undo.into_iter();
        loop {
            if let Some((label, _)) = world.next_if(|(_, at)| *at == count) {
                steps.undo.push(label);
                continue;
            }
            match mine.next() {
                Some(label) if count > 0 => {
                    steps.undo.push(label);
                    count -= 1;
                }
                _ => break,
            }
        }
        // Redo: from the tab's count up, the world step made at that count
        // comes before the tab's next own step.
        let mut count = now;
        let mut world = world_redo.into_iter().peekable();
        for label in own.redo {
            while let Some((world_label, _)) = world.next_if(|(_, at)| *at == count) {
                steps.redo.push(world_label);
            }
            steps.redo.push(label);
            count += 1;
        }
        while let Some((label, _)) = world.next_if(|(_, at)| *at == count) {
            steps.redo.push(label);
        }
        steps
    }

    /// One history's own steps: the world's, or a tab's.
    fn own_steps(&self, target: &UndoTarget) -> UndoSteps {
        match target.clone() {
            UndoTarget::World => UndoSteps {
                undo: owned(self.history.undo_labels()),
                redo: owned(self.history.redo_labels()),
            },
            UndoTarget::Studio(id) => self
                .studios()
                .into_iter()
                .find(|studio| studio.id() == id)
                .map(|studio| {
                    let (undo, redo) = studio.step_labels();
                    UndoSteps { undo, redo }
                })
                .unwrap_or_default(),
            UndoTarget::Blocks(path) => self
                .project
                .as_ref()
                .and_then(|project| {
                    project
                        .block_scripts
                        .iter()
                        .find(|document| document.path == path)
                })
                .map(|document| UndoSteps::named("Block edit", document.undo.steps()))
                .unwrap_or_default(),
            UndoTarget::EventGraph => self
                .ui_designer
                .current_gui()
                .and_then(|gui| {
                    let project = self.project.as_ref()?;
                    project.ui_graphs.iter().find(|doc| doc.gui == gui)
                })
                .map(|doc| UndoSteps::named("Graph edit", (doc.undo.len(), doc.redo.len())))
                .unwrap_or_default(),
        }
    }

    /// The world steps made from `target`'s tab that its Ctrl+Z (and
    /// Ctrl+Y) can reach: those on top of the world's undo (and redo), each
    /// with its label and the tab's own step count when it was made.
    fn world_steps_from(&self, target: &UndoTarget) -> (Vec<WorldStep>, Vec<WorldStep>) {
        let (undo, redo) = self.history.step_numbers();
        let (undo_labels, redo_labels) = (self.history.undo_labels(), self.history.redo_labels());
        let reach = |numbers: Vec<u64>, labels: Vec<&str>| -> Vec<WorldStep> {
            numbers
                .into_iter()
                .zip(labels)
                .map_while(|(number, label)| {
                    let origin = self.origin_of(number)?;
                    (origin.target == *target).then(|| (label.to_owned(), origin.own))
                })
                .collect()
        };
        (reach(undo, undo_labels), reach(redo, redo_labels))
    }

    /// Which tab the world step `number` was made from. A step made since
    /// the editor last looked ([`note_world_steps`](Self::note_world_steps))
    /// was made from the tab in use now.
    fn origin_of(&self, number: u64) -> Option<WorldStepOrigin> {
        if number > self.world_steps_seen {
            return self.origin_now();
        }
        self.world_step_origins.get(&number).cloned()
    }

    /// The tab in use, as a world step made now would note it.
    fn origin_now(&self) -> Option<WorldStepOrigin> {
        let target = self.undo_target();
        (target != UndoTarget::World).then(|| WorldStepOrigin {
            own: self.own_steps(&target).undo.len(),
            target,
        })
    }

    /// Notes which tab each world step made since the last call was made
    /// from. Called every frame and before each undo.
    pub(crate) fn note_world_steps(&mut self) {
        let last = self.history.last_number();
        if last <= self.world_steps_seen {
            return;
        }
        if let Some(origin) = self.origin_now() {
            let (undo, _) = self.history.step_numbers();
            for number in undo.into_iter().filter(|n| *n > self.world_steps_seen) {
                self.world_step_origins.insert(number, origin.clone());
            }
        }
        self.world_steps_seen = last;
    }

    /// Whether Ctrl+Z (`undo`) or Ctrl+Y takes a world step next in
    /// `target`'s tab: always for the world, and for a tab when the world
    /// step on top was made from it after its own last step.
    fn next_is_world(&self, target: &UndoTarget, undo: bool) -> bool {
        if *target == UndoTarget::World {
            return true;
        }
        let (world_undo, world_redo) = self.world_steps_from(target);
        let now = self.own_steps(target).undo.len();
        let world = if undo { world_undo } else { world_redo };
        world.first().is_some_and(|(_, at)| *at == now)
    }

    /// Whether undo can't run now: mid-drag, or while the game plays for a
    /// history Play doesn't draw.
    pub(crate) fn undo_busy(&self) -> bool {
        let target = self.undo_target();
        if self.next_is_world(&target, true) {
            return self.world_busy();
        }
        match target {
            UndoTarget::World => self.world_busy(),
            UndoTarget::Studio(id) => {
                self.playing()
                    && !self
                        .studios()
                        .into_iter()
                        .any(|studio| studio.id() == id && studio.undoes_in_play())
            }
            UndoTarget::Blocks(_) => false,
            UndoTarget::EventGraph => self.playing(),
        }
    }

    fn world_busy(&self) -> bool {
        self.viewport.is_dragging() || self.ui_designer.is_dragging() || self.playing()
    }

    /// Undoes (`undo`) or redoes one step in the history Ctrl+Z acts on.
    /// False when nothing changed.
    pub(super) fn step_undo_target(&mut self, undo: bool) -> bool {
        self.note_world_steps();
        let target = self.undo_target();
        if self.next_is_world(&target, undo) {
            return !self.world_busy() && self.step_world(undo);
        }
        if self.undo_busy() {
            return false;
        }
        match target {
            UndoTarget::World => self.step_world(undo),
            UndoTarget::Studio(id) => {
                let stepped = self
                    .studios_mut()
                    .into_iter()
                    .find(|studio| studio.id() == id)
                    .is_some_and(|studio| if undo { studio.undo() } else { studio.redo() });
                if stepped {
                    match id {
                        StudioId::DataTable => self.hand_over_tables(),
                        StudioId::Material => self.hand_over_materials(),
                        _ => {}
                    }
                }
                stepped
            }
            UndoTarget::Blocks(path) => self.step_block_script(&path, undo),
            UndoTarget::EventGraph => {
                if undo {
                    self.undo_graph()
                } else {
                    self.redo_graph()
                }
            }
        }
    }
}

/// The active tab of `dock`'s focused leaf.
pub(crate) fn focused_tab(dock: &egui_dock::DockState<Pane>) -> Option<Pane> {
    let path = dock.focused_leaf()?;
    let leaf = dock.leaf(path).ok()?;
    leaf.tabs.get(leaf.active.0).copied()
}

fn owned(labels: Vec<&str>) -> Vec<String> {
    labels.into_iter().map(str::to_owned).collect()
}
