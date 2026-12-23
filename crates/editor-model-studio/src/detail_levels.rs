//! Detail levels in Sculpt mode (`mesh_edit::detail_levels`): Add Level
//! subdivides the object keeping the level below to step back to, Lower
//! and Higher step between them (big shapes low down, fine detail high
//! up), and Delete Higher drops the levels above. Each is one undo step;
//! the mask doesn't carry across levels.

use axcenity_locale::{tr, tr_args};
use std::sync::Arc;

use axcenity_mesh_edit::detail_levels::{DetailLevels, Level, MAX_DETAIL_LEVELS};
use axcenity_mesh_edit::sculpt::regions_at_level;
use axcenity_mesh_edit::{EditMesh, vertex_paint::VertexPaint};
use eframe::egui;

use super::ModelStudio;
use super::sculpt_layers::{drop_layers, merged_note};
use crate::responsive;
use crate::theme::{self, icons};

impl ModelStudio {
    /// The active object's levels: how many and which it's on (0 the
    /// coarsest), if it has some.
    pub fn detail_levels(&self) -> Option<(usize, usize)> {
        let doc = self.doc.as_ref()?;
        let levels = doc.model.objects.get(doc.active)?.detail()?;
        Some((levels.count(), levels.current()))
    }

    /// Subdivides the active object as a new highest level, keeping the
    /// one below (starting the levels if it has none), as one undo step.
    pub fn add_detail_level(&mut self) -> Result<(), String> {
        self.change_levels(|levels, mesh, paint| match levels {
            Some(levels) => {
                let level = levels.add_level(mesh, paint)?;
                Ok((None, level))
            }
            None => {
                let (levels, level) = DetailLevels::start(mesh, paint)?;
                Ok((Some(levels), level))
            }
        })
    }

    /// Steps the active object to level `to` (0 the coarsest), as one
    /// undo step.
    pub fn step_detail_level(&mut self, to: usize) -> Result<(), String> {
        self.change_levels(|levels, mesh, paint| {
            let levels = levels.ok_or_else(|| tr("It has no detail levels").to_owned())?;
            Ok((None, levels.step(mesh, paint, to)?))
        })
    }

    /// Drops the levels above the one the active object is on, as one
    /// undo step.
    pub fn delete_higher_levels(&mut self) -> bool {
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let before = doc.snapshot();
        let Some(object) = doc.model.objects.get_mut(doc.active) else {
            return false;
        };
        let Some(levels) = object.detail() else {
            return false;
        };
        if levels.current() + 1 == levels.count() {
            return false;
        }
        let mut levels = (**levels).clone();
        levels.delete_higher();
        object.detail = (levels.count() > 1).then(|| Arc::new(levels));
        doc.record(tr("Delete Higher Levels"), before);
        true
    }

    /// `change` on the active object's levels (a copy, or none yet), its
    /// mesh and paint; the level it gives goes in place of the mesh.
    fn change_levels(
        &mut self,
        change: impl FnOnce(
            Option<&mut DetailLevels>,
            &EditMesh,
            Option<&VertexPaint>,
        ) -> Result<(Option<DetailLevels>, Level), String>,
    ) -> Result<(), String> {
        let doc = self
            .doc
            .as_mut()
            .ok_or_else(|| tr("Open a model first").to_owned())?;
        let before = doc.snapshot();
        let object = doc
            .model
            .objects
            .get_mut(doc.active)
            .ok_or_else(|| tr("Pick an object with a mesh to sculpt.").to_owned())?;
        let mesh = object
            .mesh
            .as_ref()
            .ok_or_else(|| tr("Pick an object with a mesh to sculpt.").to_owned())?;
        let mut levels = object.detail().map(|levels| (**levels).clone());
        let from = levels.as_ref().map_or(0, DetailLevels::current);
        let paint = object.vertex_paint().map(|paint| (**paint).clone());
        let (started, level) = change(levels.as_mut(), mesh, paint.as_ref())?;
        let levels = started.or(levels).expect("there are levels now");
        let label = tr_args(
            "Detail Level {level}",
            &[("level", &(levels.current() + 1))],
        );
        // Each face's region goes to the faces it splits into, or back to
        // the face they came from.
        let regions = object
            .regions()
            .and_then(|regions| regions_at_level(levels.base(), regions, from, levels.current()))
            .unwrap_or_default();
        object.regions = regions;
        let merged = drop_layers(object);
        object.mesh = Some(level.mesh);
        object.vertex_paint = level.paint.map(Arc::new);
        object.detail = Some(Arc::new(levels));
        // Other vertices: the mask doesn't fit them.
        object.mask.clear();
        doc.selection.clear();
        doc.record(&label, before);
        self.sculpt.status = merged.then(|| merged_note(&label));
        Ok(())
    }

    /// The detail levels' row in the Sculpt panel's Detail section.
    pub(super) fn detail_levels_ui(&mut self, ui: &mut egui::Ui) {
        let (count, current) = self.detail_levels().unwrap_or((1, 0));
        ui.weak(if count > 1 {
            tr_args(
                "Detail level {level} of {count}",
                &[("level", &(current + 1)), ("count", &count)],
            )
        } else {
            tr("No detail levels yet: Add Level subdivides and keeps this one").to_owned()
        });
        let top = current + 1 == count;
        let mut result = None;
        responsive::toolbar(ui, |ui| {
            if ui
                .add_enabled(
                    top && count < MAX_DETAIL_LEVELS,
                    egui::Button::new(theme::with_icon(icons::PLUS, tr("Add Level"))),
                )
                .on_hover_text(tr(
                    "Subdivide into a finer level, keeping this one to step back down to",
                ))
                .clicked()
            {
                result = Some(self.add_detail_level());
            }
            if ui
                .add_enabled(
                    current > 0,
                    egui::Button::new(theme::with_icon(icons::CARET_DOWN, tr("Lower"))),
                )
                .on_hover_text(tr(
                    "Step down a level to move big shapes; finer detail comes back when you step up",
                ))
                .clicked()
            {
                result = Some(self.step_detail_level(current.saturating_sub(1)));
            }
            if ui
                .add_enabled(
                    !top,
                    egui::Button::new(theme::with_icon(icons::CARET_UP, tr("Higher"))),
                )
                .on_hover_text(tr("Step up a level, to the finer detail"))
                .clicked()
            {
                result = Some(self.step_detail_level(current + 1));
            }
            if ui
                .add_enabled(
                    !top,
                    egui::Button::new(theme::with_icon(icons::TRASH, tr("Delete Higher"))),
                )
                .on_hover_text(tr("Drop the levels above this one"))
                .clicked()
            {
                self.delete_higher_levels();
            }
        });
        if let Some(Err(why)) = result {
            self.sculpt.status = Some(why);
        }
    }
}
