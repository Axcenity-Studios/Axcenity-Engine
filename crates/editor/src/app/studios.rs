//! The tabs that edit documents of their own (roadmap R24, feature
//! expansion AE-00.2): the Behavior Tree, Dialogue, Data Table, Material,
//! Animation, Model Studio, Tree Studio, Sequencer and Character Studio
//! tabs. Each is a [`Studio`], and [`EditorApp::studios_mut`] is the one
//! list of them, so undo and redo, "Save changes?", "Don't Save" and
//! closing a project all go through every studio without a hand-kept list
//! per question. A new studio implements the trait and joins the list.
//!
//! The world, script tabs, block scripts and UI Event Graphs are kept by
//! the app itself (their undo and saving reach into the World and the
//! project), and Character Studio's workspace has no project; those stay
//! in `documents.rs` and `edits.rs`.

use super::documents::{DocKind, Modified};
use super::*;

/// A tab with documents of its own and, usually, its own undo.
pub(crate) trait Studio {
    /// Which studio it is, for what the app does after its undo.
    fn id(&self) -> StudioId;

    /// Its tab, and whether that tab keeps an undo of its own: while it's
    /// the tab in use, Ctrl+Z and Edit ▸ Undo are this studio's
    /// (`undo_target.rs`). A studio whose edits go into the world's undo
    /// (Animation, Sequencer, Character Studio) has `None`.
    fn undo_pane(&self) -> Option<Pane> {
        None
    }

    /// Whether the mouse was over it last frame. Only used while no tab
    /// has been clicked yet (`undo_target.rs`).
    fn has_pointer(&self) -> bool {
        false
    }

    /// Whether its undo works during Play. Tables and materials do: Play
    /// draws each edit.
    fn undoes_in_play(&self) -> bool {
        false
    }

    /// Undoes its last edit. False when there was none (the world's undo
    /// comes next).
    fn undo(&mut self) -> bool {
        false
    }

    fn redo(&mut self) -> bool {
        false
    }

    /// What one of its steps is called in Edit ▸ Undo ("Material edit"),
    /// for a studio whose steps have no names of their own.
    fn step_name(&self) -> &'static str {
        "Edit"
    }

    /// How many steps Undo and Redo have in its open document.
    fn steps(&self) -> (usize, usize) {
        (0, 0)
    }

    /// Its open document's steps: those Undo can undo, newest first, then
    /// those Redo can redo, the next first (EA03-1).
    fn step_labels(&self) -> (Vec<String>, Vec<String>) {
        let (undo, redo) = self.steps();
        let name = self.step_name();
        (vec![name.to_owned(); undo], vec![name.to_owned(); redo])
    }

    /// Its documents with changes to save, for "Save changes?" and the
    /// title's `*`.
    fn unsaved(&self) -> Vec<Modified> {
        Vec::new()
    }

    /// "Don't Save": forgets its unsaved changes.
    fn discard(&mut self) {}

    /// Lets go of every open document: the project they came from is
    /// closing, or another is opening, so none may be saved into it
    /// (EA03-4).
    fn close(&mut self);
}

/// Which studio, so the app can follow up an undo (a table's edit goes to
/// `Assets`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StudioId {
    BehaviorTree,
    Dialogue,
    DataTable,
    Material,
    Animation,
    Model,
    Tree,
    Debris,
    Sequencer,
    CharacterStudio,
}

fn modified(kind: DocKind, paths: Vec<String>) -> Vec<Modified> {
    paths
        .into_iter()
        .map(|name| Modified { kind, name })
        .collect()
}

impl Studio for BehaviorTreeStudio {
    fn id(&self) -> StudioId {
        StudioId::BehaviorTree
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::BehaviorTree)
    }
    fn has_pointer(&self) -> bool {
        BehaviorTreeStudio::has_pointer(self)
    }
    fn undo(&mut self) -> bool {
        BehaviorTreeStudio::undo(self)
    }
    fn redo(&mut self) -> bool {
        BehaviorTreeStudio::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Behavior tree edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn unsaved(&self) -> Vec<Modified> {
        modified(DocKind::BehaviorTree, self.unsaved_paths())
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

impl Studio for crate::dialogue_editor::DialogueStudio {
    fn id(&self) -> StudioId {
        StudioId::Dialogue
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::Dialogue)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Dialogue edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn unsaved(&self) -> Vec<Modified> {
        modified(DocKind::Dialogue, self.unsaved_paths())
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

impl Studio for DataTableStudio {
    fn id(&self) -> StudioId {
        StudioId::DataTable
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::DataTable)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    fn undoes_in_play(&self) -> bool {
        true
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Table edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn unsaved(&self) -> Vec<Modified> {
        modified(DocKind::DataTable, self.unsaved_paths())
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

impl Studio for crate::material_editor::MaterialStudio {
    fn id(&self) -> StudioId {
        StudioId::Material
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::Material)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    fn undoes_in_play(&self) -> bool {
        true
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Material edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn unsaved(&self) -> Vec<Modified> {
        modified(DocKind::Material, self.unsaved_paths())
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

/// The Animation tab's clips and state machines are written as they're
/// edited and undone through the world's history; only what isn't written
/// yet counts as unsaved.
impl Studio for AnimationStudio {
    fn id(&self) -> StudioId {
        StudioId::Animation
    }
    fn unsaved(&self) -> Vec<Modified> {
        modified(DocKind::Animation, self.unwritten_paths())
    }
    fn discard(&mut self) {
        self.forget_unwritten();
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

impl Studio for crate::model_studio::ModelStudio {
    fn id(&self) -> StudioId {
        StudioId::Model
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::ModelStudio)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    // Model edits undo during Play too, as they always have: the model
    // isn't part of the running game.
    fn undoes_in_play(&self) -> bool {
        true
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn steps(&self) -> (usize, usize) {
        let (undo, redo) = self.step_labels();
        (undo.len(), redo.len())
    }
    fn step_labels(&self) -> (Vec<String>, Vec<String>) {
        let Some(doc) = &self.doc else {
            return (Vec::new(), Vec::new());
        };
        let (undo, redo) = doc.step_labels();
        let owned = |labels: Vec<&str>| labels.into_iter().map(str::to_owned).collect();
        (owned(undo), owned(redo))
    }
    fn unsaved(&self) -> Vec<Modified> {
        let Some(doc) = self.doc.as_ref().filter(|doc| doc.unsaved()) else {
            return Vec::new();
        };
        let name = if doc.path.is_empty() {
            "A new model in the Model Studio".to_owned()
        } else {
            doc.path.clone()
        };
        vec![Modified {
            kind: DocKind::Model,
            name,
        }]
    }
    fn discard(&mut self) {
        if self.doc.as_ref().is_some_and(|doc| doc.unsaved()) {
            self.doc = None;
        }
    }
    fn close(&mut self) {
        self.doc = None;
    }
}

impl Studio for crate::tree_studio::TreeStudio {
    fn id(&self) -> StudioId {
        StudioId::Tree
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::TreeStudio)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Tree edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn unsaved(&self) -> Vec<Modified> {
        let Some(document) = self.document.as_ref().filter(|doc| doc.unsaved()) else {
            return Vec::new();
        };
        vec![Modified {
            kind: DocKind::Tree,
            name: document.path.clone(),
        }]
    }
    fn discard(&mut self) {
        if Self::unsaved(self) {
            *self = Self::default();
        }
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

/// The Debris Studio writes each edit into the project as it's made, so
/// nothing is unsaved: closing only lets go of the recipe.
impl Studio for crate::debris_studio::DebrisStudio {
    fn id(&self) -> StudioId {
        StudioId::Debris
    }
    fn undo_pane(&self) -> Option<Pane> {
        Some(Pane::DebrisStudio)
    }
    fn has_pointer(&self) -> bool {
        Self::has_pointer(self)
    }
    fn undo(&mut self) -> bool {
        Self::undo(self)
    }
    fn redo(&mut self) -> bool {
        Self::redo(self)
    }
    fn step_name(&self) -> &'static str {
        "Rock or wood edit"
    }
    fn steps(&self) -> (usize, usize) {
        Self::steps(self)
    }
    fn close(&mut self) {
        Self::close(self);
    }
}

/// A sequence's edits are world undo steps and its file is written as it's
/// edited, so the Sequencer only lets go of its document.
impl Studio for crate::sequencer::Sequencer {
    fn id(&self) -> StudioId {
        StudioId::Sequencer
    }
    fn close(&mut self) {
        self.doc = None;
    }
}

/// The Character Studio tab: its lip sync is the document that can be
/// unsaved (rig and expression edits are saved as they're made).
impl Studio for crate::character_studio::CharacterStudio {
    fn id(&self) -> StudioId {
        StudioId::CharacterStudio
    }
    fn unsaved(&self) -> Vec<Modified> {
        let lip_sync = &self.lip_sync;
        if !lip_sync.dirty {
            return Vec::new();
        }
        let name = lip_sync
            .path
            .clone()
            .unwrap_or_else(|| "A lip sync in the Character Studio tab".to_owned());
        vec![Modified {
            kind: DocKind::LipSync,
            name,
        }]
    }
    fn discard(&mut self) {
        if self.lip_sync.dirty {
            self.lip_sync = Default::default();
        }
    }
    fn close(&mut self) {
        *self = Self::default();
    }
}

impl EditorApp {
    /// Every studio, in the order undo asks them and "Save changes?" lists
    /// their documents.
    pub(crate) fn studios(&self) -> [&dyn Studio; 10] {
        [
            &self.behavior,
            &self.dialogues,
            &self.data_tables,
            &self.materials,
            &*self.animation,
            &self.model_studio,
            &*self.tree_studio,
            &*self.debris_studio,
            &self.sequencer,
            &*self.character_studio,
        ]
    }

    /// [`studios`](Self::studios), to change.
    pub(crate) fn studios_mut(&mut self) -> [&mut dyn Studio; 10] {
        [
            &mut self.behavior,
            &mut self.dialogues,
            &mut self.data_tables,
            &mut self.materials,
            &mut *self.animation,
            &mut self.model_studio,
            &mut *self.tree_studio,
            &mut *self.debris_studio,
            &mut self.sequencer,
            &mut *self.character_studio,
        ]
    }
}
