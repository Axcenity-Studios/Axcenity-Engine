//! Physics Drop in the editor: the ribbon's **Physics Drop** button drops
//! the selected parts under physics without pressing Play
//! (`crate::physics_drop` simulates them on a copy of the world), and the
//! panel at the bottom of the viewport keeps where they landed (Apply, one
//! undo step) or puts them back (Discard). `docs/editor/physics-drop.md`.
//!
//! While a drop runs, the dropped parts' positions are written into the
//! edit world each frame inside [`World::unrecorded`], so Collaborate
//! doesn't send every frame of the fall and undo never sees them. Apply
//! puts the parts back where they started, still unrecorded, and then
//! moves them to where they landed as an ordinary recorded change. Undo,
//! Play and opening another world end a drop first; Save applies it, so
//! the saved file is what's on screen.

use axcenity_core::{InstanceId, Value, Vector3};

use super::*;
use crate::physics_drop::{DropSim, DropState, MAX_SECONDS};
use crate::widgets::{Role, Tip};

/// The editor's state for Physics Drop.
pub(crate) struct PhysicsDrop {
    /// The drop running now, with where its parts were when it started.
    /// Boxed: a world and a physics world are big, and the editor's state
    /// lives on the stack in tests.
    running: Option<Box<Running>>,
    /// How much a drop scatters things (0 to 1), kept between drops.
    pub(super) scatter: f32,
    /// How many drops have started: each gets its own scatter.
    started: u64,
}

impl Default for PhysicsDrop {
    fn default() -> Self {
        Self {
            running: None,
            scatter: 0.25,
            started: 0,
        }
    }
}

impl PhysicsDrop {
    /// Whether a drop is running (or settled, waiting for Apply or Discard).
    pub(super) fn active(&self) -> bool {
        self.running.is_some()
    }
}

/// A drop in progress.
struct Running {
    sim: DropSim,
    /// What each dropped part was before the drop, for Apply's undo step.
    before: Vec<(InstanceId, history::Snapshot)>,
    /// Each dropped part's `Position` and `Orientation` before the drop.
    start: Vec<(InstanceId, Vector3, Vector3)>,
}

/// What the panel asked for.
enum PanelAction {
    Apply,
    Discard,
    Restart,
    Pause(bool),
}

impl EditorApp {
    /// Whether the ribbon's Physics Drop button can start a drop now.
    pub(in crate::app) fn can_physics_drop(&self) -> bool {
        !self.playing()
            && !self.physics_drop.active()
            && crate::physics_drop::any_droppable(&self.world, &self.tool_parts())
    }

    /// Starts dropping the selected parts (and the parts welded to them).
    pub(in crate::app) fn start_physics_drop(&mut self) {
        if self.playing() || self.viewport.is_dragging() {
            return;
        }
        if self.physics_drop.active() {
            self.discard_physics_drop();
        }
        let chosen = self.tool_parts();
        let seed = self.physics_drop.started;
        let Some(sim) = DropSim::start(
            &self.world,
            self.assets.clone(),
            &chosen,
            self.physics_drop.scatter,
            seed,
        ) else {
            self.output
                .warning("Physics Drop: select the parts to drop (or a Model holding them).");
            return;
        };
        self.physics_drop.started += 1;
        self.history.seal();
        let before = sim
            .parts()
            .iter()
            .map(|&part| (part, history::snapshot(&self.world, part)))
            .collect();
        let start = sim
            .parts()
            .iter()
            .map(|&part| {
                let read = |name| {
                    self.world
                        .get(part)
                        .and_then(|instance| instance.property(name))
                        .and_then(Value::as_vector3)
                        .unwrap_or_default()
                };
                (part, read("Position"), read("Orientation"))
            })
            .collect();
        self.physics_drop.running = Some(Box::new(Running { sim, before, start }));
    }

    /// Steps a running drop by this frame's time and shows its parts where
    /// they are now, and takes Enter (Apply) and Escape (Discard). Called
    /// once a frame, before the editor's own keys.
    pub(super) fn physics_drop_frame(&mut self, ctx: &egui::Context) {
        if !self.physics_drop.active() {
            return;
        }
        if self.play.is_some() {
            self.discard_physics_drop();
            return;
        }
        // The keys, unless a text box has them.
        if !ctx.egui_wants_keyboard_input() {
            let (apply, discard) = ctx.input_mut(|input| {
                let apply = input.consume_key(egui::Modifiers::NONE, egui::Key::Enter);
                let discard = !apply && input.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
                (apply, discard)
            });
            if apply {
                self.apply_physics_drop();
            } else if discard {
                self.discard_physics_drop();
            }
            if apply || discard {
                ctx.request_repaint();
                return;
            }
        }
        let seconds = ctx.input(|input| input.stable_dt) as f64;
        if self.step_physics_drop(seconds) {
            ctx.request_repaint();
        }
    }

    /// Simulates `seconds` of a running drop and shows its parts where
    /// they are now. False if nothing moved (no drop, paused or settled).
    pub(super) fn step_physics_drop(&mut self, seconds: f64) -> bool {
        let Some(running) = &mut self.physics_drop.running else {
            return false;
        };
        if !running.sim.running() {
            return false;
        }
        running.sim.step(seconds);
        let poses: Vec<_> = running.sim.poses().collect();
        self.world.unrecorded(|world| {
            for (part, position, orientation) in poses {
                let _ = world.set_property(part, "Position", Value::Vector3(position));
                let _ = world.set_property(part, "Orientation", Value::Vector3(orientation));
            }
        });
        true
    }

    /// Keeps where the dropped parts landed, as one undo step.
    pub(in crate::app) fn apply_physics_drop(&mut self) {
        let Some(running) = self.physics_drop.running.take() else {
            return;
        };
        let landed: Vec<_> = running.sim.poses().collect();
        put_back(&mut self.world, &running.start);
        for (part, position, orientation) in landed {
            let _ = self
                .world
                .set_property(part, "Position", Value::Vector3(position));
            let _ = self
                .world
                .set_property(part, "Orientation", Value::Vector3(orientation));
        }
        let count = running.before.len();
        let changed = running
            .before
            .into_iter()
            .map(|(id, before)| history::Changed {
                id,
                after: history::snapshot(&self.world, id),
                before,
            })
            .collect();
        let label = match count {
            1 => "Physics Drop 1 part".to_owned(),
            n => format!("Physics Drop {n} parts"),
        };
        self.history
            .record_many(&mut self.world, Field::Property("Position"), label, changed);
        self.history.seal();
    }

    /// Puts the dropped parts back where they were before the drop.
    pub(in crate::app) fn discard_physics_drop(&mut self) {
        if let Some(running) = self.physics_drop.running.take() {
            put_back(&mut self.world, &running.start);
        }
    }

    /// Forgets a drop without putting anything back: its world is gone.
    pub(super) fn forget_physics_drop(&mut self) {
        self.physics_drop.running = None;
    }

    /// The Physics Drop panel at the bottom middle of the viewport, while
    /// a drop runs.
    pub(super) fn physics_drop_panel(&mut self, ctx: &egui::Context, viewport: egui::Rect) {
        let Some(running) = &self.physics_drop.running else {
            return;
        };
        let sim = &running.sim;
        let parts = sim.parts().len();
        let status = match (sim.state(), sim.paused) {
            (DropState::Settled, _) => "Settled. Apply to keep where they landed.".to_owned(),
            (DropState::TimedOut, _) => {
                format!("Stopped after {MAX_SECONDS:.0} s. Apply to keep where they are.")
            }
            (DropState::Falling, true) => format!("Paused at {:.1} s.", sim.elapsed()),
            (DropState::Falling, false) => format!("Falling… {:.1} s", sim.elapsed()),
        };
        let paused = sim.paused;
        let falling = sim.state() == DropState::Falling;
        let palette = theme::palette(ctx);
        let scatter = &mut self.physics_drop.scatter;
        let mut action = None;
        egui::Area::new(egui::Id::new("physics drop panel"))
            .pivot(egui::Align2::CENTER_BOTTOM)
            .fixed_pos(viewport.center_bottom() - egui::vec2(0.0, 16.0))
            .constrain_to(viewport)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_max_width(420.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(theme::with_icon(
                                    icons::ARROW_LINE_DOWN,
                                    "Physics Drop",
                                ))
                                .strong(),
                            );
                            let noun = if parts == 1 { "part" } else { "parts" };
                            ui.label(
                                egui::RichText::new(format!("{parts} {noun}"))
                                    .color(palette.text_secondary),
                            );
                        });
                        ui.label(status);
                        ui.horizontal(|ui| {
                            ui.label("Scatter");
                            axcenity_editor_kit::numeric::slider(
                                ui,
                                "scatter",
                                scatter,
                                0.0..=1.0,
                                "",
                            )
                            .tip(
                                "How hard each part is tossed sideways and spun as it \
                                     starts to fall, so a pile spreads out. Restart to drop \
                                     again with it.",
                            );
                        });
                        ui.horizontal(|ui| {
                            let apply = widgets::button(
                                Role::Primary,
                                Some(icons::CHECK),
                                "Apply",
                                &palette,
                            );
                            if ui
                                .add(apply)
                                .tip("Keep where the parts landed (Enter). One undo step.")
                                .clicked()
                            {
                                action = Some(PanelAction::Apply);
                            }
                            let discard = widgets::button(
                                Role::Secondary,
                                Some(icons::X),
                                "Discard",
                                &palette,
                            );
                            if ui
                                .add(discard)
                                .tip("Put the parts back where they were (Escape).")
                                .clicked()
                            {
                                action = Some(PanelAction::Discard);
                            }
                            let restart = widgets::button(
                                Role::Ghost,
                                Some(icons::ARROW_COUNTER_CLOCKWISE),
                                "Restart",
                                &palette,
                            );
                            if ui
                                .add(restart)
                                .tip("Put the parts back and drop them again.")
                                .clicked()
                            {
                                action = Some(PanelAction::Restart);
                            }
                            if falling {
                                let (icon, label) = if paused {
                                    (icons::PLAY, "Resume")
                                } else {
                                    (icons::PAUSE, "Pause")
                                };
                                let pause =
                                    widgets::button(Role::Ghost, Some(icon), label, &palette);
                                if ui.add(pause).clicked() {
                                    action = Some(PanelAction::Pause(!paused));
                                }
                            }
                        });
                    });
            });
        match action {
            Some(PanelAction::Apply) => self.apply_physics_drop(),
            Some(PanelAction::Discard) => self.discard_physics_drop(),
            Some(PanelAction::Restart) => self.restart_physics_drop(),
            Some(PanelAction::Pause(pause)) => {
                if let Some(running) = &mut self.physics_drop.running {
                    running.sim.paused = pause;
                }
            }
            None => {}
        }
        if action.is_some() {
            ctx.request_repaint();
        }
    }

    /// Puts the dropped parts back and drops the same parts again, with
    /// the Scatter set now.
    fn restart_physics_drop(&mut self) {
        let Some(running) = self.physics_drop.running.take() else {
            return;
        };
        put_back(&mut self.world, &running.start);
        let parts = running.sim.parts().to_vec();
        let (selection, selected) = (self.selection.clone(), self.selected);
        self.selection = parts;
        self.selected = None;
        self.start_physics_drop();
        self.selection = selection;
        self.selected = selected;
    }
}

/// Moves parts back to `start`, unrecorded: the edit world as it was
/// before the drop showed them falling.
fn put_back(world: &mut World, start: &[(InstanceId, Vector3, Vector3)]) {
    world.unrecorded(|world| {
        for &(part, position, orientation) in start {
            let _ = world.set_property(part, "Position", Value::Vector3(position));
            let _ = world.set_property(part, "Orientation", Value::Vector3(orientation));
        }
    });
}

#[cfg(test)]
#[path = "physics_drop_tests.rs"]
mod tests;
