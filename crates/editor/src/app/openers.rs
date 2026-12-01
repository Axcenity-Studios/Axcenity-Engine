//! The start screens of the tabs that edit something which may already
//! exist (the kit's `opener.rs` draws them): what each tab can open, found
//! by scanning the open place and the project's files, the items edited
//! there lately (per project, saved with the editor's settings), and what
//! a click on one does. A tab shows its start screen while nothing is
//! open in it; selecting in the Explorer still opens things as before.
//!
//! Files are keyed by their project path; objects by `object:` and their
//! dotted path (`World::full_name`), so they're found again after a
//! restart.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use axcenity_core::{ClassName, InstanceId, World};
use serde::{Deserialize, Serialize};

use super::*;
use crate::opener::{self, Create, Item, Opener, Picked};
use crate::theme::{self, icons};

/// How many items each tab remembers per project, and how many projects.
const RECENT_PER_TAB: usize = 6;
const PROJECTS_REMEMBERED: usize = 50;
/// What an object's key starts with.
pub(super) const OBJECT: &str = "object:";

/// The tabs with a start screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(crate) enum Editor {
    Animation,
    UiDesigner,
    Material,
    Sequencer,
    ModelStudio,
    BehaviorTree,
    Dialogue,
    DataTable,
    Effect,
    CharacterStudio,
}

impl Editor {
    pub(super) fn title(self) -> &'static str {
        match self {
            Editor::Animation => "Animation",
            Editor::UiDesigner => "UI Designer",
            Editor::Material => "Material",
            Editor::Sequencer => "Sequencer",
            Editor::ModelStudio => "Model Studio",
            Editor::BehaviorTree => "Behavior Tree",
            Editor::Dialogue => "Dialogue",
            Editor::DataTable => "Data Table",
            Editor::Effect => "Effect",
            Editor::CharacterStudio => "Character Studio",
        }
    }

    pub(super) fn icon(self) -> &'static str {
        match self {
            Editor::Animation => theme::AnimKind::Animator.icon(),
            Editor::UiDesigner => icons::LAYOUT,
            Editor::Material => icons::SPHERE,
            Editor::Sequencer => icons::FILM_SLATE,
            Editor::ModelStudio => icons::POLYGON,
            Editor::BehaviorTree => icons::BRAIN,
            Editor::Dialogue => icons::CHAT_CIRCLE_TEXT,
            Editor::DataTable => icons::TABLE,
            Editor::Effect => icons::SPARKLE,
            Editor::CharacterStudio => icons::USER_FOCUS,
        }
    }

    /// What the tab is for, and how to get something into it.
    fn sentence(self) -> &'static str {
        match self {
            Editor::Animation => {
                "Pick up a clip, a state machine or an animated object below, or select a Part, \
                 Model or UI element in the Explorer to animate it."
            }
            Editor::UiDesigner => "Pick a ScreenGui to lay out.",
            Editor::Material => {
                "Pick a material to edit its look, or make a new one. Every part using it \
                 changes as you edit."
            }
            Editor::Sequencer => "Pick a sequence to lay out its cutscene, or make a new one.",
            Editor::ModelStudio => {
                "Pick a model to edit its meshes, or make a New shape above. Edit in Model \
                 Studio on a MeshPart or a model in Assets opens one too."
            }
            Editor::BehaviorTree => {
                "A behavior tree decides where a NavigationAgent walks during Play. Pick one, \
                 or select an agent and press New tree to give it one."
            }
            Editor::Dialogue => {
                "A dialogue is lines, choices, conditions and actions wired from a Start. Give \
                 a ProximityPrompt one in its Dialogue property and it runs when the prompt is \
                 triggered. Pick one, or select a ProximityPrompt and press New dialogue."
            }
            Editor::DataTable => {
                "A data table holds rows of values a game's scripts read, such as each \
                 weapon's Damage, Range and Icon. Pick one, or make a new one."
            }
            Editor::Effect => {
                "Pick an effect to play it here and edit its modules, or select a \
                 ParticleEmitter, or the part or model holding one."
            }
            Editor::CharacterStudio => {
                "Pick a character to edit its face, or select a MeshPart whose model has blend \
                 shapes or eye and jaw bones, or its FaceControls."
            }
        }
    }

    /// The found list's heading.
    fn found_title(self) -> &'static str {
        match self {
            Editor::UiDesigner | Editor::Effect | Editor::CharacterStudio => "In this place",
            Editor::Animation => "In this place and project",
            _ => "In this project",
        }
    }

    fn nothing_found(self) -> &'static str {
        match self {
            Editor::Animation => {
                "Nothing is animated yet: no Animators in this place, and no clips or state \
                 machines in the project."
            }
            Editor::UiDesigner => "There's no ScreenGui in this place yet.",
            Editor::Material => "The project has no materials yet.",
            Editor::Sequencer => "The project has no sequences yet.",
            Editor::ModelStudio => "The project has no models yet. Import one, or make a shape.",
            Editor::BehaviorTree => "The project has no behavior trees yet.",
            Editor::Dialogue => "The project has no dialogues yet.",
            Editor::DataTable => "The project has no data tables yet.",
            Editor::Effect => "There are no ParticleEmitters in this place yet.",
            Editor::CharacterStudio => "No characters with FaceControls in this place yet.",
        }
    }

    /// The file name endings left out of a file's shown name.
    fn suffixes(self) -> &'static [&'static str] {
        match self {
            Editor::Animation => &[".anim.json", ".statemachine.json"],
            Editor::Material => &[".material.json"],
            Editor::Sequencer => &[".sequence.json"],
            Editor::BehaviorTree => &[".behaviortree.json"],
            Editor::Dialogue => &[".dialogue.json"],
            Editor::DataTable => &[".data.json"],
            _ => &[],
        }
    }

    /// Whether the tab edits objects in the place (and not only files).
    fn edits_objects(self) -> bool {
        matches!(
            self,
            Editor::Animation | Editor::UiDesigner | Editor::Effect | Editor::CharacterStudio
        )
    }

    /// The objects in `world` the tab edits, each once, in tree order.
    fn objects(self, world: &World) -> Vec<InstanceId> {
        let mut found = Vec::new();
        let mut push = |id: InstanceId| {
            if !found.contains(&id) {
                found.push(id);
            }
        };
        for id in world.descendants_iter(world.root()) {
            let Some(instance) = world.get(id) else {
                continue;
            };
            match (self, instance.class()) {
                // What an Animator animates: what holds it.
                (Editor::Animation, ClassName::Animator) => {
                    if let Some(parent) = instance.parent() {
                        push(parent);
                    }
                }
                (Editor::UiDesigner, ClassName::ScreenGui) => push(id),
                (Editor::Effect, ClassName::ParticleEmitter) => {
                    if let Some(root) = crate::effect_editor::effect_root(world, Some(id)) {
                        push(root);
                    }
                }
                (Editor::CharacterStudio, ClassName::FaceControls) => {
                    if let Some(target) = crate::character_studio::face_target(world, Some(id)) {
                        push(target.part);
                    }
                }
                _ => {}
            }
        }
        found
    }
}

/// The items each tab edited lately, per project folder, newest first.
/// Saved with the editor's settings under [`RecentEdits::KEY`].
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct RecentEdits {
    projects: BTreeMap<String, BTreeMap<Editor, Vec<String>>>,
    /// The project folders, most recently used last, so the oldest go first.
    #[serde(default)]
    order: Vec<String>,
}

impl RecentEdits {
    pub(super) const KEY: &'static str = "recent edits";

    /// Remembers that `key` was opened in `editor` in the project at `folder`.
    pub(crate) fn used(&mut self, folder: &Path, editor: Editor, key: &str) {
        let project = folder.display().to_string();
        let keys = self
            .projects
            .entry(project.clone())
            .or_default()
            .entry(editor)
            .or_default();
        if keys.first().map(String::as_str) == Some(key) {
            return;
        }
        keys.retain(|known| known != key);
        keys.insert(0, key.to_owned());
        keys.truncate(RECENT_PER_TAB);
        if self.order.last() != Some(&project) {
            self.order.retain(|known| *known != project);
            self.order.push(project);
            while self.order.len() > PROJECTS_REMEMBERED {
                let oldest = self.order.remove(0);
                self.projects.remove(&oldest);
            }
        }
    }

    /// What `editor` opened lately in the project at `folder`, newest first.
    pub(crate) fn of(&self, folder: &Path, editor: Editor) -> &[String] {
        self.projects
            .get(&folder.display().to_string())
            .and_then(|editors| editors.get(&editor))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn to_text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Saved text, or nothing remembered if it doesn't read.
    pub(super) fn from_text(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }
}

/// The start screens' state: what's recent, and the objects found in the
/// world as last scanned.
#[derive(Default)]
pub(crate) struct Openers {
    pub(crate) recent: RecentEdits,
    /// Each tab's objects, with the stamp of the world they were read from.
    found: HashMap<Editor, (u64, Vec<(InstanceId, Item)>)>,
    /// What each tab's slot had open last frame, so it's noted only when
    /// it changes.
    seen: HashMap<(Editor, u8), String>,
}

/// What `items`' keys in `recent` are, in `recent`'s order: only those
/// still there.
pub(crate) fn recent_items(found: &[Item], recent: &[String]) -> Vec<Item> {
    recent
        .iter()
        .filter_map(|key| found.iter().find(|item| item.key == *key).cloned())
        .collect()
}

/// `files` as items, each named without `suffixes` and with `icon`.
fn file_items(files: &[String], icon: &'static str, suffixes: &[&str]) -> Vec<Item> {
    files
        .iter()
        .map(|path| {
            let suffix = suffixes
                .iter()
                .find(|suffix| path.ends_with(*suffix))
                .copied()
                .unwrap_or("");
            Item::file(path, icon, suffix)
        })
        .collect()
}

/// An object's item: its name, and the path of what holds it.
fn object_item(world: &World, id: InstanceId) -> Option<Item> {
    let instance = world.get(id)?;
    let path = world.full_name(id)?;
    let detail = instance
        .parent()
        .and_then(|parent| world.full_name(parent))
        .unwrap_or_default();
    Some(Item::new(
        format!("{OBJECT}{path}"),
        theme::class_icon(instance.class()),
        instance.name(),
        detail,
    ))
}

/// A name not yet in `taken`: `base`, then `base2`, `base3`…
pub(super) fn unique_name(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut name = base.to_owned();
    let mut number = 2;
    while taken(&name) {
        name = format!("{base}{number}");
        number += 1;
    }
    name
}

impl EditorApp {
    /// The objects `editor` edits in the shown world, read again only when
    /// the world changed.
    fn found_objects(&mut self, editor: Editor) -> &[(InstanceId, Item)] {
        if !editor.edits_objects() {
            return &[];
        }
        let world = shown(&self.world, &self.play);
        let stamp = search::stamp_of((
            std::ptr::from_ref(world) as usize,
            self.play.is_some(),
            world.structure_version(),
            world.revision_version(),
        ));
        let fresh = self
            .openers
            .found
            .get(&editor)
            .is_some_and(|(known, _)| *known == stamp);
        if !fresh {
            let items = editor
                .objects(world)
                .into_iter()
                .filter_map(|id| Some((id, object_item(world, id)?)))
                .collect();
            self.openers.found.insert(editor, (stamp, items));
        }
        &self.openers.found[&editor].1
    }

    /// Notes what `editor` has open in its `slot` (a tab can have a file
    /// and an object open at once): remembered as recent when it changes.
    pub(crate) fn note_opened(&mut self, editor: Editor, slot: u8, key: Option<String>) {
        let Some(key) = key else {
            self.openers.seen.remove(&(editor, slot));
            return;
        };
        if self.openers.seen.get(&(editor, slot)) == Some(&key) {
            return;
        }
        self.openers.seen.insert((editor, slot), key.clone());
        if let Some(project) = &self.project {
            self.openers.recent.used(&project.folder, editor, &key);
        }
    }

    /// Notes the object `id` as what `editor` has open in `slot`.
    pub(crate) fn note_object(&mut self, editor: Editor, slot: u8, id: Option<InstanceId>) {
        let world = shown(&self.world, &self.play);
        let key = id
            .and_then(|id| world.full_name(id))
            .map(|path| format!("{OBJECT}{path}"));
        self.note_opened(editor, slot, key);
    }

    /// What `editor`'s start screen lists: what it opened lately, then
    /// everything found (`files`, then the place's objects).
    pub(crate) fn opener_items(
        &mut self,
        editor: Editor,
        files: &[String],
    ) -> (Vec<Item>, Vec<Item>) {
        let mut found: Vec<Item> = self
            .found_objects(editor)
            .iter()
            .map(|(_, item)| item.clone())
            .collect();
        let icon = match editor {
            Editor::Animation => crate::asset_browser::AssetKind::Animation.icon(),
            _ => editor.icon(),
        };
        let mut file_list = file_items(files, icon, editor.suffixes());
        if editor == Editor::Animation {
            for item in &mut file_list {
                if item.key.ends_with(".statemachine.json") {
                    item.icon = theme::AnimKind::StateMachine.icon();
                }
            }
        }
        found.extend(file_list);
        let recent = match &self.project {
            Some(project) => recent_items(&found, self.openers.recent.of(&project.folder, editor)),
            None => Vec::new(),
        };
        (recent, found)
    }

    /// Draws `editor`'s start screen in what's left of `ui`, with `files`
    /// and `creates`. An object picked is selected here; a file picked or
    /// a create pressed is returned for the tab to do.
    pub(crate) fn opener(
        &mut self,
        ui: &mut egui::Ui,
        editor: Editor,
        files: &[String],
        creates: &[Create],
    ) -> Option<Picked> {
        let (recent, found) = self.opener_items(editor, files);
        let editable = self.project.is_some() && !self.playing();
        let opener = Opener {
            id: editor.title(),
            icon: editor.icon(),
            title: editor.title(),
            sentence: editor.sentence(),
            creates,
            recent: &recent,
            found: &found,
            found_title: editor.found_title(),
            nothing_found: editor.nothing_found(),
            editable,
        };
        let picked = opener::show(ui, &opener)?;
        if let Picked::Open(key) = &picked
            && let Some(path) = key.strip_prefix(OBJECT)
        {
            self.select_finding_owner(path);
            ui.ctx().request_repaint();
            return None;
        }
        ui.ctx().request_repaint();
        Some(picked)
    }

    /// The Animation tab's start screen items, for it to draw inside its
    /// own panel: its clips and state machines, and the place's animated
    /// objects.
    pub(crate) fn animation_opener(&mut self, files: &[String]) -> crate::animation::StartItems {
        let (recent, found) = self.opener_items(Editor::Animation, files);
        crate::animation::StartItems { recent, found }
    }

    /// Opens what an object key names in the shown world: selects it.
    pub(crate) fn pick_object(&mut self, key: &str) {
        if let Some(path) = key.strip_prefix(OBJECT) {
            self.select_finding_owner(path);
        }
    }

    /// The editor's ScreenGuis edited lately that are still there, newest
    /// first, for the UI Designer to show when nothing is selected.
    pub(crate) fn recent_screen_guis(&mut self) -> Vec<InstanceId> {
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return Vec::new();
        };
        let keys = self.openers.recent.of(&folder, Editor::UiDesigner).to_vec();
        if keys.is_empty() {
            return Vec::new();
        }
        let guis = self.found_objects(Editor::UiDesigner);
        keys.iter()
            .filter_map(|key| {
                guis.iter()
                    .find(|(_, item)| item.key == *key)
                    .map(|(id, _)| *id)
            })
            .collect()
    }
}
