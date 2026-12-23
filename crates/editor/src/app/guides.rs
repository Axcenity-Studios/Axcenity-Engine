//! Guides (`docs/editor/sketches.md`, Guides): the Guide and Angle Guide
//! tools leave `Guide` Instances in a Guides folder in the Workspace, one
//! undo step each, and Delete All Guides takes them away in one.

use axcenity_core::{ClassName, InstanceId, Value, Vector3};
use axcenity_locale::tr;
use axcenity_render::glam::Vec3;

use super::*;
use crate::viewport::guide_tool::{GuideAction, GuideToolKind};

/// The folder in the Workspace that new guides go into.
const FOLDER: &str = "Guides";

fn tidy(v: Vec3) -> Vector3 {
    let round = |x: f32| (x * 10_000.0).round() / 10_000.0 + 0.0;
    Vector3::new(round(v.x), round(v.y), round(v.z))
}

impl EditorApp {
    /// The Guide or Angle Guide tool on, or off when it already was.
    pub(super) fn toggle_guide_tool(&mut self, kind: GuideToolKind) {
        if self.guide_tool == Some(kind) {
            self.guide_tool = None;
            self.viewport.guide_tool.stop();
            return;
        }
        self.put_left_button_tools_away();
        self.guide_tool = Some(kind);
        self.output.info(match kind {
            GuideToolKind::Line => tr(
                "Guide: drag from an edge for a guide line along it, or from a corner for a \
                 guide point. Type a distance and press Enter for an exact one. Drawing snaps \
                 to guides. Esc puts the tool away.",
            ),
            GuideToolKind::Angle => tr(
                "Angle Guide: click a corner, then click again to set the angle from its edge, \
                 or type degrees and press Enter. Esc puts the tool away.",
            ),
        });
    }

    /// What a guide tool did in the viewport.
    pub(super) fn guide_action(&mut self, action: GuideAction) {
        match action {
            GuideAction::Stop => {
                self.guide_tool = None;
                self.viewport.guide_tool.stop();
            }
            GuideAction::Add { point, direction } => {
                self.add_guide(point, direction);
            }
        }
    }

    /// A new guide through `point` along `direction` (a guide point when
    /// it's zero), in the Workspace's Guides folder, as one undo step.
    pub(super) fn add_guide(&mut self, point: Vec3, direction: Vec3) -> Option<InstanceId> {
        let before = self.world.clone();
        let folder = self.guides_folder();
        let guide = self.world.create(ClassName::Guide).ok()?;
        let base = if direction == Vec3::ZERO {
            "Guide Point"
        } else {
            "Guide"
        };
        let name = tree::unique_name(&self.world, folder, base);
        let _ = self.world.set_name(guide, &name);
        let _ = self
            .world
            .set_property(guide, "Point", Value::Vector3(tidy(point)));
        let _ = self.world.set_property(
            guide,
            "Direction",
            Value::Vector3(tidy(direction.normalize_or_zero())),
        );
        let _ = self.world.set_parent(guide, Some(folder));
        self.history
            .record_world(&mut self.world, format!("Add {name}"), before);
        self.history.seal();
        Some(guide)
    }

    /// The Workspace's Guides folder, made if there isn't one yet (within
    /// the step being recorded).
    fn guides_folder(&mut self) -> InstanceId {
        let workspace = self.world.workspace();
        let found = self.world.get(workspace).and_then(|w| {
            w.children().iter().copied().find(|&child| {
                self.world
                    .get(child)
                    .is_some_and(|c| c.class() == ClassName::Folder && c.name() == FOLDER)
            })
        });
        if let Some(folder) = found {
            return folder;
        }
        let folder = self
            .world
            .create(ClassName::Folder)
            .expect("folders can be made");
        let _ = self.world.set_name(folder, FOLDER);
        let _ = self.world.set_parent(folder, Some(workspace));
        folder
    }

    /// Takes every guide in the Workspace away, as one undo step (and the
    /// Guides folder, once it's empty).
    pub(super) fn delete_all_guides(&mut self) {
        let guides: Vec<InstanceId> = axcenity_core::guides::guides(&self.world)
            .into_iter()
            .map(|(id, _)| id)
            .filter(|&id| !self.world.is_locked(id))
            .collect();
        if guides.is_empty() {
            self.output.info(tr("There are no guides to delete."));
            return;
        }
        let before = self.world.clone();
        let mut folders = Vec::new();
        for &guide in &guides {
            if let Some(parent) = self.world.get(guide).and_then(|g| g.parent()) {
                folders.push(parent);
            }
            let _ = self.world.destroy(guide);
        }
        for folder in folders {
            let empty_guides_folder = self.world.get(folder).is_some_and(|f| {
                f.class() == ClassName::Folder && f.name() == FOLDER && f.children().is_empty()
            });
            if empty_guides_folder {
                let _ = self.world.destroy(folder);
            }
        }
        self.forget_selection_outside_tree();
        self.history
            .record_world(&mut self.world, "Delete All Guides".to_owned(), before);
        self.history.seal();
    }
}
