//! Sculpt layers in Sculpt mode (`mesh_edit::sculpt_layers`, ZBrush-style
//! stage 7): **New Layer** keeps the strokes after it apart from the shape
//! under them, so each layer can be turned up, down or the other way by its
//! amount (-1 to 2), hidden, merged down or deleted later. Strokes go into
//! the picked layer, or the **Base** when it's picked. Each change is an
//! undo step (a drag of an amount is one); picking a layer isn't one.
//!
//! The **Restore** brush pulls the surface back: with a layer picked, to the
//! shape without it (taking the layer away where it brushes); with the base
//! picked, to the shape **Keep Shape** kept.
//!
//! Layers keep one move per vertex, so an operation that makes new
//! vertices (Voxel Remesh, Subdivide, Live detail, another detail level)
//! merges them into the shape, and says so.

use std::sync::Arc;

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::DocObject;
use axcenity_mesh_edit::sculpt::SculptTool;
use axcenity_mesh_edit::sculpt_layers::{MAX_SCULPT_LAYERS, RestoreTo, SculptLayers};
use axcenity_render::glam::Vec3;
use eframe::egui;

use super::ModelStudio;
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets;

/// What changed in `object`'s mesh since its layers' shape, put into the
/// picked layer (or the base). Not an undo step: the shape stays the same.
pub(super) fn take_into_layers(object: &mut DocObject) {
    let Some(mut layers) = object.sculpt_layers().map(|layers| (**layers).clone()) else {
        return;
    };
    let Some(mesh) = &object.mesh else {
        return;
    };
    if layers.take_in(mesh.positions()) {
        object.sculpt_layers = Some(Arc::new(layers));
    }
}

/// Drops `object`'s layers (its mesh is getting new vertices). True if it
/// had some.
pub(super) fn drop_layers(object: &mut DocObject) -> bool {
    let had = object.sculpt_layers().is_some();
    object.sculpt_layers = None;
    had
}

/// The status after `what` merged the layers into the shape.
pub(super) fn merged_note(what: &str) -> String {
    tr_args(
        "{what} made new points, so the sculpt layers were merged into the shape (Undo brings them back)",
        &[("what", &what)],
    )
}

impl ModelStudio {
    /// The active object's sculpt layers, if it has some.
    pub fn sculpt_layers(&self) -> Option<&SculptLayers> {
        let doc = self.doc.as_ref()?;
        Some(&**doc.model.objects.get(doc.active)?.sculpt_layers()?)
    }

    /// Why a stroke that moves the surface can't start now: the picked
    /// layer is hidden or at about 0.
    pub(super) fn layer_blocks_strokes(&self) -> Option<String> {
        let layer = self.sculpt_layers()?.active_layer()?;
        (!layer.takes_strokes()).then(|| {
            tr_args(
                "Show “{layer}” and turn its amount up to sculpt into it",
                &[("layer", &layer.name)],
            )
        })
    }

    /// Before a stroke of `tool`: what changed since goes into the layers,
    /// and where the Restore brush pulls back to (for Restore). Why not, if
    /// the stroke can't start.
    pub(super) fn layers_before_stroke(
        &mut self,
        tool: SculptTool,
    ) -> Result<Option<Vec<Vec3>>, String> {
        if tool == SculptTool::Mask {
            return Ok(None);
        }
        if let Some(doc) = &mut self.doc
            && let Some(object) = doc.model.objects.get_mut(doc.active)
        {
            take_into_layers(object);
        }
        let shapes = self.sculpt.paint.shape || tool.drags() || tool == SculptTool::Restore;
        if shapes && let Some(why) = self.layer_blocks_strokes() {
            return Err(why);
        }
        if tool != SculptTool::Restore {
            return Ok(None);
        }
        self.sculpt_layers()
            .and_then(SculptLayers::restore_positions)
            .map(Some)
            .ok_or_else(|| {
                tr("Restore has nothing to pull back to: pick a sculpt layer, or Keep Shape first")
                    .to_owned()
            })
    }

    /// `change` on the active object's layers (new ones if it has none),
    /// after what changed since went into them; the mesh becomes their
    /// shape. One undo step named `label`; with `join`, the changes after
    /// it join that step until the edit ends (a drag).
    fn change_layers(
        &mut self,
        label: &str,
        join: bool,
        change: impl FnOnce(&mut SculptLayers) -> Result<(), String>,
    ) -> Result<(), String> {
        let doc = self
            .doc
            .as_mut()
            .ok_or_else(|| tr("Open a model first").to_owned())?;
        let index = doc.active;
        let object = doc
            .model
            .objects
            .get(index)
            .ok_or_else(|| tr("Pick an object with a mesh to sculpt.").to_owned())?;
        let mesh = object
            .mesh
            .as_ref()
            .ok_or_else(|| tr("Pick an object with a mesh to sculpt.").to_owned())?;
        let mut layers = object
            .sculpt_layers()
            .map_or_else(|| SculptLayers::new(mesh), |layers| (**layers).clone());
        layers.take_in(mesh.positions());
        change(&mut layers)?;
        let shape = layers.shape();
        // The sculpt drawn now, if it's this object's mesh as it is: moved
        // to the new shape rather than made again.
        let cache = self
            .sculpt
            .cache
            .as_mut()
            .filter(|cache| cache.object == index && cache.revision == doc.revision);
        if join && doc.layer_edit == Some((index, doc.undo.len())) {
            doc.revision += 1;
        } else {
            let before = doc.snapshot();
            doc.record(label, before);
            doc.layer_edit = join.then_some((index, doc.undo.len()));
        }
        let object = &mut doc.model.objects[index];
        object.sculpt_layers = (!layers.is_empty()).then(|| Arc::new(layers));
        let mesh = object.mesh.as_mut().expect("it has a mesh");
        match cache {
            Some(cache) => {
                if cache.sculpt.move_all_to(&shape) {
                    cache.sculpt.write_back(mesh);
                }
                cache.revision = doc.revision;
            }
            None => {
                let changed: Vec<u32> = (0..shape.len() as u32)
                    .filter(|&v| mesh.position(v) != shape[v as usize])
                    .collect();
                let to: Vec<Vec3> = changed.iter().map(|&v| shape[v as usize]).collect();
                mesh.set_positions(&changed, &to);
            }
        }
        Ok(())
    }

    /// A new empty layer on top of the active object's, picked, as one
    /// undo step.
    pub fn add_sculpt_layer(&mut self) -> Result<(), String> {
        let count = self
            .sculpt_layers()
            .map_or(0, |layers| layers.layers().len());
        let name = tr_args("Layer {number}", &[("number", &(count + 1))]);
        self.change_layers(tr("New Layer"), false, |layers| {
            layers.add_layer(name).map(|_| ())
        })
    }

    /// Picks layer `layer` (or with `None` the base) for strokes to go
    /// into. Not an undo step.
    pub fn pick_sculpt_layer(&mut self, layer: Option<usize>) {
        let Some(doc) = &mut self.doc else {
            return;
        };
        let Some(object) = doc.model.objects.get_mut(doc.active) else {
            return;
        };
        take_into_layers(object);
        let Some(mut layers) = object.sculpt_layers().map(|layers| (**layers).clone()) else {
            return;
        };
        if layers.active() == layer {
            return;
        }
        layers.set_active(layer);
        object.sculpt_layers = Some(Arc::new(layers));
        // Saved with the model, as the mask is.
        doc.masks_changed = true;
    }

    /// Layer `layer`'s amount (-1 to 2). A drag is one undo step.
    pub fn set_sculpt_layer_amount(&mut self, layer: usize, amount: f32) {
        let _ = self.change_layers(tr("Layer Amount"), true, |layers| {
            layers.set_amount(layer, amount);
            Ok(())
        });
    }

    /// Shows or hides layer `layer`, as one undo step.
    pub fn set_sculpt_layer_shown(&mut self, layer: usize, shown: bool) {
        let label = if shown {
            tr("Show Layer")
        } else {
            tr("Hide Layer")
        };
        let _ = self.change_layers(label, false, |layers| {
            layers.set_shown(layer, shown);
            Ok(())
        });
    }

    /// Renames layer `layer`; typing is one undo step.
    pub fn rename_sculpt_layer(&mut self, layer: usize, name: String) {
        let _ = self.change_layers(tr("Rename Layer"), true, |layers| {
            layers.rename(layer, name);
            Ok(())
        });
    }

    /// Puts the picked layer into the one below it (or the base), keeping
    /// the shape, as one undo step.
    pub fn merge_sculpt_layer_down(&mut self) -> Result<(), String> {
        let layer = self
            .sculpt_layers()
            .and_then(SculptLayers::active)
            .ok_or_else(|| tr("Pick a layer to merge").to_owned())?;
        self.change_layers(tr("Merge Layer Down"), false, |layers| {
            layers.merge_down(layer)
        })
    }

    /// Takes the picked layer away, and what it adds, as one undo step.
    pub fn delete_sculpt_layer(&mut self) -> Result<(), String> {
        let layer = self
            .sculpt_layers()
            .and_then(SculptLayers::active)
            .ok_or_else(|| tr("Pick a layer to delete").to_owned())?;
        self.change_layers(tr("Delete Layer"), false, |layers| {
            layers.delete(layer);
            Ok(())
        })
    }

    /// Keeps the shape as it is now for the Restore brush, as one undo
    /// step.
    pub fn keep_sculpt_shape(&mut self) -> Result<(), String> {
        self.change_layers(tr("Keep Shape"), false, |layers| {
            let shape = layers.shape();
            layers.keep(&shape);
            Ok(())
        })
    }

    /// Forgets the kept shape, as one undo step.
    pub fn forget_sculpt_shape(&mut self) -> Result<(), String> {
        self.change_layers(tr("Forget Kept Shape"), false, |layers| {
            layers.forget_kept();
            Ok(())
        })
    }

    /// The Layers section of the Sculpt panel.
    pub(super) fn sculpt_layers_ui(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Layers"));
        let summary = self.sculpt_layers().map(|layers| {
            (
                layers
                    .layers()
                    .iter()
                    .map(|layer| (layer.name.clone(), layer.amount, layer.shown))
                    .collect::<Vec<_>>(),
                layers.active(),
                layers.has_kept(),
                layers.restore_to(),
            )
        });
        let (rows, active, kept, restore_to) = summary.unwrap_or_default();
        let mut result: Option<Result<(), String>> = None;
        if rows.is_empty() {
            ui.weak(tr(
                "No layers yet: New Layer keeps the strokes after it apart, to turn up, down \
                 or off later",
            ));
        } else {
            if ui
                .selectable_label(active.is_none(), tr("Base"))
                .on_hover_text(tr(
                    "The shape under the layers; strokes go into it while it's picked",
                ))
                .clicked()
            {
                self.pick_sculpt_layer(None);
            }
            // The top layer first, as they stack.
            for (k, (name, amount, shown)) in rows.iter().enumerate().rev() {
                ui.horizontal(|ui| {
                    let eye = if *shown { icons::EYE } else { icons::EYE_SLASH };
                    if ui
                        .small_button(eye)
                        .on_hover_text(tr("Show or hide what this layer adds"))
                        .clicked()
                    {
                        self.set_sculpt_layer_shown(k, !shown);
                    }
                    if ui
                        .selectable_label(active == Some(k), name)
                        .on_hover_text(tr("Pick it: strokes go into this layer"))
                        .clicked()
                    {
                        self.pick_sculpt_layer(Some(k));
                    }
                    let mut value = *amount;
                    if ui
                        .add(egui::Slider::new(&mut value, -1.0..=2.0).fixed_decimals(2))
                        .on_hover_text(tr(
                            "How much of its strokes it adds: 1 as sculpted, 0 none, -1 the \
                             other way, 2 twice",
                        ))
                        .changed()
                    {
                        self.set_sculpt_layer_amount(k, value);
                    }
                });
            }
            if let Some(k) = active
                && let Some((name, _, _)) = rows.get(k)
            {
                responsive::form(ui, "studio sculpt layer name", |ui| {
                    ui.label(tr("Name"));
                    let mut text = name.clone();
                    if ui.text_edit_singleline(&mut text).changed() && !text.trim().is_empty() {
                        self.rename_sculpt_layer(k, text);
                    }
                    ui.end_row();
                });
            }
        }
        responsive::toolbar(ui, |ui| {
            if ui
                .add_enabled(
                    rows.len() < MAX_SCULPT_LAYERS,
                    egui::Button::new(theme::with_icon(icons::STACK_PLUS, tr("New Layer"))),
                )
                .on_hover_text(tr("A new layer on top: the strokes after it go into it"))
                .clicked()
            {
                result = Some(self.add_sculpt_layer());
            }
            let shown = active.and_then(|k| rows.get(k)).is_some_and(|row| row.2);
            if ui
                .add_enabled(
                    shown,
                    egui::Button::new(theme::with_icon(icons::ARROW_LINE_DOWN, tr("Merge Down"))),
                )
                .on_hover_text(tr(
                    "Put the picked layer into the one below it, keeping the shape",
                ))
                .clicked()
            {
                result = Some(self.merge_sculpt_layer_down());
            }
            if ui
                .add_enabled(
                    active.is_some(),
                    egui::Button::new(theme::with_icon(icons::TRASH, tr("Delete Layer"))),
                )
                .on_hover_text(tr("Take the picked layer away, and what it adds"))
                .clicked()
            {
                result = Some(self.delete_sculpt_layer());
            }
        });
        ui.weak(match restore_to {
            Some(RestoreTo::WithoutLayer(k)) => tr_args(
                "Restore brush: back to the shape without “{layer}”",
                &[("layer", &rows.get(k).map_or("", |row| row.0.as_str()))],
            ),
            Some(RestoreTo::Kept) => tr("Restore brush: back to the kept shape").to_owned(),
            None => tr("Restore brush: pick a layer, or Keep Shape, to have a shape to go back to")
                .to_owned(),
        });
        responsive::toolbar(ui, |ui| {
            if ui
                .button(theme::with_icon(icons::BOOKMARK_SIMPLE, tr("Keep Shape")))
                .on_hover_text(tr(
                    "Keep the shape as it is now, for the Restore brush to pull back to",
                ))
                .clicked()
            {
                result = Some(self.keep_sculpt_shape());
            }
            if ui
                .add_enabled(
                    kept,
                    egui::Button::new(theme::with_icon(icons::X, tr("Forget Kept Shape"))),
                )
                .clicked()
            {
                result = Some(self.forget_sculpt_shape());
            }
        });
        if let Some(Err(why)) = result {
            self.sculpt.status = Some(why);
        }
        // A drag or typing goes on changing the same step.
        let busy = ui.ctx().dragged_id().is_some() || ui.ctx().memory(|m| m.focused().is_some());
        if !busy && let Some(doc) = &mut self.doc {
            doc.layer_edit = None;
        }
    }
}
