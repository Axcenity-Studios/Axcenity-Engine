//! The Transit bar along the Scene View's bottom (layout A with B's
//! floating pill, Paul 2026-12-29), the same pill as the floor plan's and
//! the terrain's (`scene_pill.rs`): the line's three steps, 1 Draw the
//! track, 2 Add stations, 3 Watch it run, then what ends or starts the
//! step being done: Done drawing, Done adding, or Play. It's where the
//! pointer is while track is drawn and stations are clicked, so ending a
//! step never needs a scroll down the Transit panel, whose cards keep the
//! words, names and settings (`transit_steps.rs`).

use super::scene_pill;
use super::transit_steps::{Step, step_of};
use super::*;
use axcenity_locale::{tr, tr_args};
use axcenity_procedural::transit;

/// What a click in the bar asked for.
#[derive(Default)]
struct Asks {
    draw: bool,
    add: bool,
    /// Done drawing or Done adding: the step being done ends.
    done: bool,
    play: bool,
    /// Add an announcer voice: Settings ▸ Voices opens.
    voice: bool,
}

/// The announcer's voice, for the bar (`transit_voices.rs`).
enum Voice {
    /// Its lines being made by themselves: how many of how many.
    Making { made: usize, total: usize },
    /// No voice installed to read the announcements.
    None,
    /// Nothing to show: every line made, or none to make.
    Quiet,
}

/// Where the line is, for the bar.
pub(in crate::app) struct Where {
    pub step: Step,
    pub bus: bool,
    pub drawing: bool,
    pub adding: bool,
    /// Nothing keeps it from running once it has two stops.
    pub ready: bool,
}

impl EditorApp {
    /// Whether the Transit bar is along the Scene View's bottom: a line
    /// being made in edit mode (not a ferry route, nor while a floor plan
    /// is edited: that has its own bar there). The terrain's bar gives way
    /// to it.
    pub(in crate::app) fn transit_bar_shows(&self) -> bool {
        !self.playing()
            && !self.transit.ferry.on
            && self.floor_plan_editing().is_none()
            && self.transit_in_use()
            && self.edited_line().is_some()
    }

    /// Where the Transit panel's line is, while the bar shows.
    pub(in crate::app) fn transit_bar(&mut self) -> Option<Where> {
        if !self.transit_bar_shows() {
            return None;
        }
        let bus = self.edited_line_is_bus();
        let ways = self.ways(bus);
        let (_, found) = self.edited_route()?;
        let ready = found.problems.is_empty() && found.route.is_some();
        let stops = if bus {
            let ids: Vec<InstanceId> = found.stops.iter().map(|s| s.id).collect();
            transit::bus_calls(&self.world, &ids).len()
        } else {
            found.stops.len()
        };
        Some(Where {
            step: step_of(ways, stops),
            bus,
            drawing: self.transit.drawing_track && self.road_tool.is_some(),
            adding: self.transit.adding,
            ready,
        })
    }

    /// Draws the Transit bar over `scene` while a line is being made.
    pub(super) fn transit_pill(&mut self, ctx: &egui::Context, scene: egui::Rect) {
        let Some(at) = self.transit_bar() else {
            return;
        };
        // The step lit: the one being done, else the first not done.
        let shown = if at.drawing {
            Step::Track
        } else if at.adding {
            Step::Stations
        } else {
            at.step
        };
        let wide = scene.width() >= scene_pill::NAMED_STEPS_FROM;
        let track_done = at.step != Step::Track;
        let stations_done = at.step == Step::Run;
        let (first, second) = if at.bus {
            (tr("Roads"), tr("Add stops"))
        } else {
            (tr("Draw the track"), tr("Add stations"))
        };
        let voices = &self.transit.voices;
        let voice = if voices.busy() {
            Voice::Making {
                made: voices.made,
                total: voices.total,
            }
        } else if at.step == Step::Run
            && self.missing_voice_lines() > 0
            && super::transit_voices::announcer(&self.installed_voices()).is_none()
        {
            Voice::None
        } else {
            Voice::Quiet
        };
        let mut asks = Asks::default();
        scene_pill::scene_pill(ctx, scene, "transit", |ui| {
            let steps = [
                (Step::Track, icons::PATH, first, track_done, true),
                (
                    Step::Stations,
                    icons::MAP_PIN_PLUS,
                    second,
                    stations_done,
                    track_done,
                ),
                (
                    Step::Run,
                    icons::PLAY,
                    tr("Watch it run"),
                    false,
                    stations_done,
                ),
            ];
            for (number, (step, icon, name, done, open)) in steps.into_iter().enumerate() {
                let chip = ui.add_enabled_ui(open, |ui| {
                    scene_pill::step_chip(ui, number + 1, icon, name, step == shown, done, wide)
                });
                if chip.inner.clicked() {
                    match step {
                        Step::Track => asks.draw = true,
                        Step::Stations => asks.add = true,
                        Step::Run => asks.done = true,
                    }
                }
            }
            scene_pill::divider(ui);
            if at.drawing {
                let label = if at.bus {
                    tr("Done drawing the road")
                } else {
                    tr("Done drawing the track")
                };
                if scene_pill::icon_tool(ui, true, icons::CHECK, label)
                    .on_hover_text(tr(
                        "Double-click or Enter ends the track too; Esc keeps what's laid.",
                    ))
                    .clicked()
                {
                    asks.done = true;
                }
            } else if at.adding {
                let label = if at.bus {
                    tr("Done adding stops")
                } else {
                    tr("Done adding")
                };
                if scene_pill::icon_tool(ui, true, icons::CHECK, label)
                    .on_hover_text(tr(
                        "Stop adding: what you clicked stays. Esc does the same.",
                    ))
                    .clicked()
                {
                    asks.done = true;
                }
            } else {
                match at.step {
                    Step::Track => {
                        let label = if at.bus {
                            tr("Draw a road")
                        } else {
                            tr("Draw track")
                        };
                        if scene_pill::icon_tool(ui, false, icons::PATH, label).clicked() {
                            asks.draw = true;
                        }
                    }
                    Step::Stations => {
                        if scene_pill::icon_tool(ui, false, icons::MAP_PIN_PLUS, second).clicked() {
                            asks.add = true;
                        }
                    }
                    Step::Run => {
                        let more = if at.bus {
                            tr("Add more stops")
                        } else {
                            tr("Add more stations")
                        };
                        if scene_pill::icon_tool(ui, false, icons::MAP_PIN_PLUS, more).clicked() {
                            asks.add = true;
                        }
                    }
                }
            }
            if at.step == Step::Run && !at.drawing {
                scene_pill::divider(ui);
                let palette = theme::palette(ui.ctx());
                let play = ui
                    .add_enabled(
                        at.ready,
                        crate::widgets::button(
                            crate::widgets::Role::Primary,
                            Some(icons::PLAY),
                            tr("Play to watch it run"),
                            &palette,
                        ),
                    )
                    .on_disabled_hover_text(tr(
                        "Waiting for the problem in the Transit panel to be fixed.",
                    ));
                if play.clicked() {
                    asks.play = true;
                }
            }
            match voice {
                Voice::Making { made, total } => {
                    scene_pill::divider(ui);
                    ui.spinner();
                    ui.label(tr_args(
                        "Announcer voice: {made} of {total}",
                        &[("made", &made), ("total", &total)],
                    ))
                    .on_hover_text(tr(
                        "Each announcement is being read aloud and saved in the project, so trains and stations say it after the chime.",
                    ));
                }
                Voice::None => {
                    scene_pill::divider(ui);
                    if scene_pill::icon_tool(ui, false, icons::USER_SOUND, tr("Add an announcer voice"))
                        .on_hover_text(tr(
                            "Trains and stations chime and show their words. Install a voice in Settings ▸ Voices and every announcement is read aloud by itself.",
                        ))
                        .clicked()
                    {
                        asks.voice = true;
                    }
                }
                Voice::Quiet => {}
            }
        });
        if asks.voice {
            self.open_voice_settings();
        }
        if asks.done || asks.play {
            self.end_transit_step();
        }
        if asks.draw && !at.drawing {
            self.start_drawing_track();
        } else if asks.add && !at.adding {
            self.end_transit_step();
            self.transit.adding = true;
        }
        if asks.play {
            self.play_to_watch();
        }
    }

    /// Ends drawing track or adding stations, as Esc does: what's laid
    /// and clicked stays.
    pub(in crate::app) fn end_transit_step(&mut self) {
        if self.transit.drawing_track && self.road_tool.is_some() {
            self.road_tool = None;
            self.stop_laying();
            self.viewport.road_tool.stop();
        }
        self.transit.adding = false;
    }
}
