//! Debug › Animator Inspector… (AP6): during Play, what the selected
//! animated thing is doing, live: its state machine's state and how far
//! through it is, the state it's blending from, its layers, the
//! AnimationTracks and Animations playing over it, its parameters, the
//! events it fired lately and its root motion; for a Motion Matching state
//! (MM5), the clip and frame playing and the last search's cost broken
//! down by feature. The selected MeshPart, its
//! Animator or a Model holding one all show it; with nothing animated
//! selected, it lists what is animated to pick from. Looking changes
//! nothing.

use axcenity_anim::{AnimatorView, MatchView};
use axcenity_core::Parameter;
use axcenity_locale::{tr, tr_args};

use super::*;

/// Whether the inspector is open, and the thing picked from its list.
#[derive(Default)]
pub(super) struct AnimatorInspector {
    pub open: bool,
    /// Picked from the list while nothing animated is selected.
    picked: Option<InstanceId>,
}

/// What the window shows this frame.
pub(super) enum Showing {
    /// Not playing: nothing animates.
    Stopped,
    /// Playing, nothing animated selected or picked: these are.
    Choose(Vec<(InstanceId, String)>),
    View(Box<AnimatorView>, String),
}

impl EditorApp {
    pub(super) fn open_animator_inspector(&mut self) {
        self.animator_inspector.open = true;
    }

    /// What the inspector shows: the first selected thing that's animated
    /// (or holds or is in something animated), else the one picked.
    pub(super) fn animator_showing(&self) -> Showing {
        let Some(play) = &self.play else {
            return Showing::Stopped;
        };
        let world = play.world();
        let view = self
            .selection
            .iter()
            .chain(&self.animator_inspector.picked)
            .find_map(|&id| play.inspect_animator(id));
        match view {
            Some(view) => {
                let name = world.full_name(view.owner).unwrap_or_default();
                Showing::View(Box::new(view), name)
            }
            None => Showing::Choose(
                play.animated()
                    .into_iter()
                    .map(|id| (id, world.full_name(id).unwrap_or_default()))
                    .collect(),
            ),
        }
    }

    /// Each frame: the window, while open.
    pub(super) fn animator_inspector_window(&mut self, ctx: &egui::Context) {
        if !self.animator_inspector.open {
            return;
        }
        let showing = self.animator_showing();
        if matches!(showing, Showing::View(..)) {
            // It's live: keep drawing while the game runs.
            ctx.request_repaint();
        }
        let mut open = true;
        let mut picked = None;
        crate::widgets::tool_window(icons::BONE, tr("Animator Inspector"))
            .size(egui::vec2(380.0, 460.0))
            .show(ctx, &mut open, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match &showing {
                    Showing::Stopped => {
                        ui.label(tr(
                            "Press Play to watch Animators at work. Then select an animated \
                             MeshPart, its Animator or a Model holding one.",
                        ));
                    }
                    Showing::Choose(animated) if animated.is_empty() => {
                        ui.label(tr("Nothing is animated in this game."));
                    }
                    Showing::Choose(animated) => {
                        ui.label(tr("Select an animated part, or pick one:"));
                        for (id, name) in animated {
                            if ui.selectable_label(false, name).clicked() {
                                picked = Some(*id);
                            }
                        }
                    }
                    Showing::View(view, name) => animator_view(ui, view, name),
                });
            });
        if let Some(id) = picked {
            self.animator_inspector.picked = Some(id);
        }
        self.animator_inspector.open &= open;
    }
}

/// One animated thing's snapshot.
fn animator_view(ui: &mut egui::Ui, view: &AnimatorView, name: &str) {
    ui.strong(name);
    if !view.posed {
        ui.weak(tr(
            "Its skeleton isn't posed (no rigged model, or nothing moves bones).",
        ));
    }
    if let Some(machine) = &view.machine {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("State machine")).strong());
        egui::Grid::new("animator inspector machine")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                ui.label(tr("File"));
                ui.label(&machine.path);
                ui.end_row();
                ui.label(tr("State"));
                ui.add(
                    egui::ProgressBar::new(machine.progress as f32).text(format!(
                        "{}  {:.2} / {:.2} s",
                        machine.state,
                        machine.progress * machine.duration,
                        machine.duration
                    )),
                );
                ui.end_row();
                if let Some(fade) = &machine.fade {
                    ui.label(tr("Blending from"));
                    ui.add(egui::ProgressBar::new(fade.weight as f32).text(tr_args(
                        "{from} over {seconds} s",
                        &[
                            ("from", &fade.from),
                            ("seconds", &format!("{:.2}", fade.seconds)),
                        ],
                    )));
                    ui.end_row();
                }
                if let Some(inertia) = &machine.inertia {
                    ui.label(tr("Inertializing from"));
                    ui.add(egui::ProgressBar::new(inertia.weight as f32).text(tr_args(
                        "{from} over {seconds} s",
                        &[
                            ("from", &inertia.from),
                            ("seconds", &format!("{:.2}", inertia.seconds)),
                        ],
                    )));
                    ui.end_row();
                }
                ui.label(tr("Root motion"));
                ui.label(format!(
                    "{:.3}, {:.3}, {:.3}  turn {:.1}°",
                    machine.root_travel.x,
                    machine.root_travel.y,
                    machine.root_travel.z,
                    machine.root_yaw.to_degrees()
                ));
                ui.end_row();
            });
        if let Some(matching) = &machine.matching {
            matching_view(ui, matching);
        }
        if !machine.layers.is_empty() {
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("Layers")).strong());
            egui::Grid::new("animator inspector layers")
                .num_columns(2)
                .striped(true)
                .show(ui, |ui| {
                    for layer in &machine.layers {
                        ui.label(&layer.name);
                        ui.add(egui::ProgressBar::new(layer.weight as f32).text(tr_args(
                            "{state}  weight {weight}",
                            &[
                                ("state", &layer.state),
                                ("weight", &format!("{:.2}", layer.weight)),
                            ],
                        )));
                        ui.end_row();
                    }
                });
        }
    } else if view.animator.is_none() {
        ui.weak(tr("It has no Animator."));
    } else {
        ui.weak(tr("Its Animator has no state machine."));
    }
    if let Some(path) = &view.trajectory
        && let (Some(now), Some(last)) = (path.points.first(), path.points.last())
    {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Predicted path")).strong());
        let (dx, dz) = (
            last.position.x - now.position.x,
            last.position.z - now.position.z,
        );
        let turn = (last.facing - now.facing + std::f32::consts::PI)
            .rem_euclid(std::f32::consts::TAU)
            - std::f32::consts::PI;
        ui.label(format!(
            "{:.1} units in {:.1} s, turning {:.0}°",
            dx.hypot(dz),
            last.time,
            turn.to_degrees()
        ))
        .on_hover_text(tr(
            "Where it means to go (MM2); the Skeletons overlay draws it",
        ));
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Playing over it")).strong());
    if view.playing.is_empty() {
        ui.weak(tr("No AnimationTracks or Animations."));
    }
    egui::Grid::new("animator inspector playing")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for playing in &view.playing {
                let clip = playing
                    .clip
                    .rsplit('/')
                    .next()
                    .unwrap_or(&playing.clip)
                    .to_owned();
                ui.label(clip).on_hover_text(&playing.clip);
                ui.add(
                    egui::ProgressBar::new(playing.progress as f32).text(tr_args(
                        "weight {weight}",
                        &[("weight", &format!("{:.2}", playing.weight))],
                    )),
                );
                ui.end_row();
            }
        });
    if !view.parameters.is_empty() {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("Parameters")).strong());
        egui::Grid::new("animator inspector parameters")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for (name, value) in &view.parameters {
                    ui.label(name);
                    ui.monospace(parameter_text(value));
                    ui.end_row();
                }
            });
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Fired lately")).strong());
    if view.fired.is_empty() {
        ui.weak(tr("Nothing yet."));
    }
    for fired in &view.fired {
        ui.horizontal(|ui| {
            ui.weak(tr_args(
                "{seconds} s ago",
                &[("seconds", &format!("{:.1}", fired.seconds_ago))],
            ));
            ui.label(&fired.what);
        });
    }
}

/// A Motion Matching state's frame and last search (MM5): the clip and
/// frame playing, how fast, and what each feature group added to the best
/// frame's cost, as bars against the largest.
pub(super) fn matching_view(ui: &mut egui::Ui, matching: &MatchView) {
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("Motion matching")).strong());
    let clip = matching
        .clip
        .rsplit('/')
        .next()
        .unwrap_or(&matching.clip)
        .trim_end_matches(axcenity_anim::CLIP_EXTENSION)
        .to_owned();
    egui::Grid::new("animator inspector matching")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            ui.label(tr("Motion Set"));
            ui.label(matching.set.rsplit('/').next().unwrap_or(&matching.set))
                .on_hover_text(&matching.set);
            ui.end_row();
            // The clip on its own row and its time and rate on the next, so
            // a long name is cut short (whole on hover) rather than pushing
            // the numbers off the panel.
            ui.label(tr("Playing"));
            let mirrored = if matching.mirrored {
                tr(" (mirrored)")
            } else {
                ""
            };
            ui.add(egui::Label::new(format!("{clip}{mirrored}")).truncate())
                .on_hover_text(&matching.clip);
            ui.end_row();
            ui.label("");
            ui.label(format!("{:.2} s, ×{:.2}", matching.time, matching.rate));
            ui.end_row();
            ui.label(tr("Frame"));
            ui.label(tr_args(
                "{frame} of {frames}",
                &[("frame", &matching.frame), ("frames", &matching.frames)],
            ));
            ui.end_row();
            ui.label(tr("Searches"));
            ui.label(tr_args(
                "{searches}, jumped {jumps} times",
                &[("searches", &matching.searches), ("jumps", &matching.jumps)],
            ));
            ui.end_row();
            if let Some(settling) = matching.settling {
                ui.label(tr("Settling"));
                ui.add(
                    egui::ProgressBar::new(settling as f32)
                        .desired_width(bar_width(ui))
                        .text(format!("{:.0}%", settling * 100.0)),
                )
                .on_hover_text(tr("A jump's offsets dying away"));
                ui.end_row();
            }
        });
    let Some((frame, cost, costs, stayed)) = matching.best else {
        return;
    };
    ui.label(tr_args(
        if stayed {
            "Best frame {frame}, cost {cost}, so it played on"
        } else {
            "Best frame {frame}, cost {cost}"
        },
        &[("frame", &frame), ("cost", &format!("{cost:.3}"))],
    ))
    .on_hover_text(tr("The last search's best frame; a lower cost fits better"));
    // Each group's share: its name, its value beside the bar (a small cost's
    // bar is too short to hold its number), and the bar against the largest.
    let largest = costs.iter().copied().fold(f32::EPSILON, f32::max);
    egui::Grid::new("animator inspector matching costs")
        .num_columns(3)
        .show(ui, |ui| {
            for ((_, _, name), part) in axcenity_anim::motion_db::GROUPS.iter().zip(costs) {
                ui.label(*name);
                ui.monospace(format!("{part:.3}"));
                ui.add(egui::ProgressBar::new(part / largest).desired_width(bar_width(ui)));
                ui.end_row();
            }
        });
}

/// A bar's width in a grid cell: what's left of the row, less a margin so
/// the bar's rounded end stays inside the panel.
fn bar_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 8.0).max(24.0)
}

/// A parameter's value as the inspector shows it.
fn parameter_text(value: &Parameter) -> String {
    match value {
        Parameter::Bool(on) => on.to_string(),
        Parameter::Number(number) => format!("{number:.3}"),
        Parameter::Trigger(true) => "set".to_owned(),
        Parameter::Trigger(false) => "-".to_owned(),
    }
}
