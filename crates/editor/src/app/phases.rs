//! The Phases window (Model ▸ Measure ▸ Phases; `docs/editor/measure.md`):
//! marks the selection Existing, Demolish or New, and picks how the Scene
//! View shows the phases (`crate::phases`).

use axcenity_core::{InstanceId, Value};
use axcenity_locale::{tr, tr_args};
use eframe::egui;

use super::EditorApp;
use crate::phases::{self, ATTRIBUTE, Phase, PhaseView, phase_of};
use crate::theme::{self, icons};
use crate::widgets;

/// Whether the window is open, in egui's memory.
fn open_id() -> egui::Id {
    egui::Id::new("phases window")
}

pub(super) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(open_id())).unwrap_or(false)
}

impl EditorApp {
    /// Opens the Phases window, or closes it.
    pub(super) fn toggle_phases(&mut self, ctx: &egui::Context) {
        let open = !is_open(ctx);
        ctx.data_mut(|d| d.insert_temp(open_id(), open));
    }

    /// Shows the phases as `view` in the Scene View.
    pub(super) fn set_phase_view(&mut self, view: PhaseView) {
        self.viewport.phase_view = view;
        self.update_layer_sets();
    }

    /// Marks what's selected `phase` (or takes its mark off with `None`)
    /// as one undo step. Only what's in the Workspace has a phase.
    pub(super) fn set_phase(&mut self, phase: Option<Phase>) {
        if self.playing() {
            return;
        }
        let ids: Vec<InstanceId> = self
            .selection_roots()
            .into_iter()
            .filter(|&id| self.world.is_descendant_of(id, self.world.workspace()))
            .collect();
        if ids.is_empty() {
            return;
        }
        let label = match phase {
            Some(phase) => format!("Mark {}", phase.name()),
            None => "Clear phase".to_owned(),
        };
        let value = phase.map(|phase| Value::String(phase.name().to_owned()));
        self.history.seal();
        self.annotate(&ids, label.clone(), label, |world, id| {
            world.set_attribute(id, ATTRIBUTE, value.clone())?;
            Ok(())
        });
        self.history.seal();
        self.update_layer_sets();
    }

    pub(super) fn phases_window(&mut self, ctx: &egui::Context) {
        let mut open = is_open(ctx);
        if !open {
            return;
        }
        let roots = self.selection_roots();
        let mut marked = None;
        let mut view = None;
        widgets::tool_window(icons::BULLDOZER, tr("Phases"))
            .fit(300.0)
            .show(ctx, &mut open, |ui| {
                ui.label(
                    egui::RichText::new(tr(
                        "What a renovation does with each part: it stays (Existing), comes \
                         down (Demolish) or is built (New). Unmarked parts are Existing; \
                         marking a Model or a floor plan wall marks all of it.",
                    ))
                    .weak(),
                );
                ui.add_space(theme::space::S);
                ui.strong(tr("Mark the selection"));
                let phases: Vec<Phase> = roots.iter().map(|&id| phase_of(&self.world, id)).collect();
                let summary = match phases.first() {
                    None => tr("Nothing is selected.").to_owned(),
                    Some(first) if phases.iter().all(|p| p == first) => tr_args(
                        "{count} selected: {phase}",
                        &[("count", &phases.len()), ("phase", &tr(phases::label(*first)))],
                    ),
                    Some(_) => tr_args(
                        "{count} selected: mixed phases",
                        &[("count", &phases.len())],
                    ),
                };
                ui.label(summary);
                let editable = !roots.is_empty() && !self.playing();
                ui.horizontal_wrapped(|ui| {
                    for phase in Phase::ALL {
                        let on = !phases.is_empty() && phases.iter().all(|&p| p == phase);
                        let button = egui::Button::selectable(on, tr(phases::label(phase)));
                        if ui
                            .add_enabled(editable, button)
                            .on_hover_text(tr(phases::tip(phase)))
                            .clicked()
                        {
                            marked = Some(Some(phase));
                        }
                    }
                    if ui
                        .add_enabled(editable, egui::Button::new(tr("Clear")))
                        .on_hover_text(tr(
                            "Take the selection's own mark off: it takes the phase of what it's in.",
                        ))
                        .clicked()
                    {
                        marked = Some(None);
                    }
                });
                ui.add_space(theme::space::M);
                ui.strong(tr("Show in the Scene View"));
                for choice in PhaseView::ALL {
                    let on = self.viewport.phase_view == choice;
                    if ui
                        .radio(on, tr(choice.label()))
                        .on_hover_text(tr(choice.tip()))
                        .clicked()
                    {
                        view = Some(choice);
                    }
                }
            });
        ctx.data_mut(|d| d.insert_temp(open_id(), open));
        if let Some(phase) = marked {
            self.set_phase(phase);
        }
        if let Some(view) = view {
            self.set_phase_view(view);
        }
    }
}
