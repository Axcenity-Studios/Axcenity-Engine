//! A solid being made from a sketch, or changed (`docs/editor/sketches.md`,
//! Making a solid): Extrude, Cut, Sweep, Revolve or Loft stays open while
//! it's adjusted. Its arrow stays on it (red for a cut), and it can be
//! dragged, typed into and set in the Sketch panel as often as wanted;
//! letting go of the mouse doesn't end it. Enter or Done keeps it as one
//! undo step, and Escape takes it back as if it had never been started.
//! Leaving the sketch some other way (selecting something else, Play)
//! keeps it.
//!
//! A cut into ordinary parts (Parts, MeshParts, unions) is made when it's
//! kept, since those parts are saved as new models then; until then the
//! arrow and a red outline show how deep it goes. Sketch solids and floor
//! plan walls are cut live.

use axcenity_core::{ClassName, InstanceId, World};
use axcenity_procedural::plan_sketches;
use axcenity_procedural::sketch as sketches;
use eframe::egui;

use super::*;

/// The solid being made or changed, from the step before it started.
pub(crate) struct Shaping {
    /// The sketch it's made from.
    pub sketch: InstanceId,
    /// The newest undo step when it started: every step after it is part
    /// of it.
    start: u64,
    /// The world as it was then, for the one undo step it becomes.
    before: Box<World>,
}

impl EditorApp {
    /// Starts making or changing a solid from `sketch`, unless one already
    /// is (then it carries on).
    pub(super) fn begin_shaping(&mut self, sketch: InstanceId) {
        if self.shaping.as_ref().is_some_and(|s| s.sketch == sketch) {
            return;
        }
        // Another sketch's: keep it first.
        self.confirm_shaping();
        self.history.seal();
        self.shaping = Some(Shaping {
            sketch,
            start: self.history.top_step(),
            before: Box::new(self.world.clone()),
        });
    }

    /// Whether a solid is being made or changed from `sketch`.
    pub(super) fn shaping(&self, sketch: InstanceId) -> bool {
        self.shaping.as_ref().is_some_and(|s| s.sketch == sketch)
    }

    /// The feature being shaped in `sketch`: the selected one (or the one
    /// whose solid is selected), else the sketch's first Extrude.
    fn shaped_feature(&self, sketch: InstanceId) -> Option<InstanceId> {
        let picked = self
            .selected
            .map(|id| axcenity_core::spline::generator_of(&self.world, id).unwrap_or(id))
            .filter(|&id| {
                self.world
                    .get(id)
                    .is_some_and(|i| i.parent() == Some(sketch) && sketches::is_feature(i.class()))
            });
        picked.or_else(|| crate::viewport::sketch::shown_extrude(&self.world, sketch, None))
    }

    /// Keeps the solid being made or changed, as one undo step, cutting
    /// the ordinary parts a Cut reaches. False when none was.
    pub(super) fn confirm_shaping(&mut self) -> bool {
        let Some(shaping) = self.shaping.take() else {
            return false;
        };
        let Shaping {
            sketch,
            start,
            before,
        } = shaping;
        if self.history.top_step() < start {
            // Undone back past where it started: nothing of it is left.
            return true;
        }
        let feature = self.shaped_feature(sketch);
        let mut cut_parts = 0;
        let cuts = feature
            .and_then(|id| self.world.get(id))
            .is_some_and(|f| f.class() == ClassName::Extrude && sketches::is_cut(f));
        // A floor plan wall or floor cuts itself; parts are cut now.
        if cuts && plan_sketches::host_of(&self.world, sketch).is_none() {
            let tools = sketches::tools_of(&self.world, sketch);
            if let Some(folder) = self.project.as_ref().map(|p| p.folder.clone()) {
                let (made, problems) = self.cut_reached_parts(&tools, &folder);
                for problem in problems {
                    self.output
                        .warning(format!("Could not cut a part: {problem}."));
                }
                for (_, path) in &made {
                    self.output.info(format!("Saved the cut part in {path}."));
                }
                cut_parts = made.len();
            }
        }
        if self.history.top_step() == start && cut_parts == 0 {
            return true;
        }
        let name = self.world.get(sketch).map_or("", |s| s.name()).to_owned();
        let verb = feature
            .and_then(|id| self.world.get(id))
            .map_or("Change", |f| match f.class() {
                ClassName::Extrude if sketches::is_cut(f) => "Cut",
                ClassName::Extrude => "Extrude",
                ClassName::Sweep => "Sweep",
                ClassName::Revolve => "Revolve",
                ClassName::Loft => "Loft",
                _ => "Change",
            });
        self.history.drop_above(&mut self.world, start);
        self.history
            .record_world(&mut self.world, format!("{verb} {name}"), *before);
        self.history.seal();
        self.generate_frame();
        true
    }

    /// Takes back the solid being made or changed, as if it had never been
    /// started, and goes back to the sketch.
    pub(super) fn cancel_shaping(&mut self) {
        let Some(shaping) = self.shaping.take() else {
            return;
        };
        self.viewport.sketch.stop();
        for restored in self.history.take_back_above(&mut self.world, shaping.start) {
            self.apply_restored(restored);
        }
        self.forget_selection_outside_tree();
        if self.world.get(shaping.sketch).is_some() {
            self.select_from_viewport(Some(shaping.sketch));
        }
        self.generate_frame();
    }

    /// Enter keeps and Escape takes back the solid being made, while
    /// nothing is being dragged or typed (the arrow takes them then).
    /// Returns whether a key was taken.
    pub(super) fn shaping_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.shaping.is_none()
            || ctx.egui_wants_keyboard_input()
            || self.viewport.sketch.typing()
            || self.viewport.sketch.arrow_busy()
        {
            return false;
        }
        let pressed = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Enter) {
            self.confirm_shaping();
            return true;
        }
        if pressed(egui::Key::Escape) {
            self.cancel_shaping();
            return true;
        }
        false
    }
}
