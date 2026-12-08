//! Working the Mocap view from inside the headset: the status panel and
//! wrist menu it shows there (`axcenity_xr::hud`), and the commands read
//! from controller buttons and the wrist menu (`axcenity_xr::controls`).

use std::path::Path;
use std::sync::Arc;

use axcenity_xr::controls::{Command, Controls, MenuState};
use axcenity_xr::hud::{self, Light, MenuButton, MenuView, PanelView, Tone};
use axcenity_xr::openxr::{Showing, Shown};
use axcenity_xr::{HandSide, TrackedFrame};

use super::{Check, Mocap, Phase, Source};
use crate::animation::{Output, StudioAction};

/// Seconds of countdown before calibrating from the headset.
pub(super) const CALIBRATE_IN: f64 = 3.0;
/// Seconds a notice ("Saved Take 3") stays on the panel.
const NOTICE_FOR: f64 = 3.0;
/// The panel is drawn again at most this often (seconds).
const REDRAW: f64 = 0.1;

/// The in-headset side of the Mocap view.
pub(super) struct Inside {
    controls: Controls,
    menu: MenuState,
    /// Commands read, not yet carried out.
    pub(super) commands: Vec<Command>,
    /// Calibrating when this time comes.
    pub(super) calibrate_at: Option<f64>,
    /// A short note for the panel, its tone, and when it was given.
    notice: Option<(String, Tone, f64)>,
    /// Whether the panel shows (the menu always can).
    pub(super) panel_on: bool,
    /// What was last drawn, and when.
    drawn_panel: Option<(PanelView, f64)>,
    drawn_menu: Option<(HandSide, MenuView)>,
    shown: Shown,
    /// Controller buttons were pressed or held lately: the panel tells
    /// their uses, else the hands'.
    controllers_at: Option<f64>,
}

impl Default for Inside {
    fn default() -> Self {
        Self {
            controls: Controls::default(),
            menu: MenuState::default(),
            commands: Vec::new(),
            calibrate_at: None,
            notice: None,
            panel_on: true,
            drawn_panel: None,
            drawn_menu: None,
            shown: Shown::default(),
            controllers_at: None,
        }
    }
}

impl Inside {
    /// A fresh start for a new connection, keeping `old`'s choices.
    pub(super) fn keeping(old: &Inside) -> Self {
        Self {
            panel_on: old.panel_on,
            ..Self::default()
        }
    }

    /// Reads `frame`'s commands with the menu holding `items`.
    pub(super) fn read(&mut self, frame: &TrackedFrame, now: f64, items: &[Command]) {
        let (commands, menu) = self.controls.read(frame, now, items);
        self.commands.extend(commands);
        self.menu = menu;
        if frame.controllers.iter().flatten().next().is_some() {
            self.controllers_at = Some(now);
        }
    }

    fn notice(&mut self, text: impl Into<String>, tone: Tone, now: f64) {
        self.notice = Some((text.into(), tone, now));
    }
}

impl Mocap {
    /// The wrist menu's buttons now: Stop alone while recording (or
    /// waiting to), else the recorder's commands.
    fn menu_items(&self) -> Vec<(Command, MenuButton)> {
        let button = |label: &str, on: bool| MenuButton {
            label: label.to_owned(),
            on,
        };
        if self.phase != Phase::Idle {
            return vec![(Command::RecordOrStop, button("Stop", false))];
        }
        vec![
            (Command::RecordOrStop, button("Record", false)),
            (Command::Calibrate, button("Calibrate", false)),
            (Command::Save, button("Save", false)),
            (Command::Mirror, button("Mirror", self.mirror)),
            (
                Command::ShowPanel,
                button(
                    if self.inside.panel_on {
                        "Hide panel"
                    } else {
                        "Show panel"
                    },
                    false,
                ),
            ),
        ]
    }

    /// Reads `frames`' commands (controller buttons, the wrist menu) and
    /// calibrates when its countdown is up.
    pub(super) fn read_commands(&mut self, frames: &[TrackedFrame], now: f64) {
        let items: Vec<Command> = self.menu_items().into_iter().map(|(c, _)| c).collect();
        for frame in frames {
            self.inside.read(frame, now, &items);
        }
        if self.inside.calibrate_at.is_some_and(|at| now >= at) {
            self.inside.calibrate_at = None;
            self.calibrate_now();
            let tone = if self.calibration.is_some() {
                Tone::Done
            } else {
                Tone::Warning
            };
            let text = if self.calibration.is_some() {
                "Calibrated"
            } else {
                "Couldn't calibrate: is the headset tracking?"
            };
            self.inside.notice(text, tone, now);
        }
    }

    /// Carries out the commands read from the headset.
    pub(in crate::animation) fn run_commands(
        &mut self,
        project: &Path,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) {
        for command in std::mem::take(&mut self.inside.commands) {
            match command {
                Command::RecordOrStop => match self.phase {
                    Phase::Idle => {
                        if self.tracking() && self.solver().is_ok() {
                            self.record(now);
                        } else {
                            self.inside.notice(
                                "Pick a character to record onto",
                                Tone::Warning,
                                now,
                            );
                        }
                    }
                    Phase::Recording => {
                        if let Err(why) = self.stop(now) {
                            self.inside.notice(why.clone(), Tone::Warning, now);
                            output.warning(why);
                        }
                    }
                    Phase::WaitingForHands { .. } | Phase::Counting { .. } => {
                        self.phase = Phase::Idle;
                        self.inside.notice("Stopped", Tone::Normal, now);
                    }
                },
                Command::Calibrate => {
                    if self.phase == Phase::Idle {
                        self.inside.calibrate_at = Some(now + CALIBRATE_IN);
                    }
                }
                Command::Save => match self.save(project, actions) {
                    Ok(clips) => {
                        let name = clips
                            .first()
                            .and_then(|clip| clip.rsplit('/').next())
                            .map(|file| file.trim_end_matches(".anim.json").to_owned())
                            .unwrap_or_default();
                        self.inside.notice(format!("Saved {name}"), Tone::Done, now);
                    }
                    Err(why) => {
                        self.inside.notice(why.clone(), Tone::Warning, now);
                        output.warning(why);
                    }
                },
                Command::Mirror => {
                    self.mirror = !self.mirror;
                    self.calibration = None;
                    self.resolve(now);
                    let text = if self.mirror {
                        "Mirror on"
                    } else {
                        "Mirror off"
                    };
                    self.inside.notice(text, Tone::Normal, now);
                }
                Command::ShowPanel => self.inside.panel_on = !self.inside.panel_on,
            }
        }
    }

    /// What the panel shows now.
    pub(in crate::animation) fn panel_view(&self, now: f64) -> PanelView {
        let mut view = PanelView {
            detail: self.keys_line(),
            ..PanelView::default()
        };
        let left = |at: f64| format!("{:.0}", (at - now).ceil().max(1.0));
        let notice = self
            .inside
            .notice
            .as_ref()
            .filter(|(_, _, at)| now - at <= NOTICE_FOR);
        if let Some(at) = self.inside.calibrate_at {
            view.title = "Calibrating".to_owned();
            view.tone = Tone::Warning;
            view.big = Some(left(at));
            view.detail = "Stand up straight and look ahead".to_owned();
        } else {
            match self.phase {
                Phase::Counting { at } => {
                    view.title = "Get ready".to_owned();
                    view.tone = Tone::Warning;
                    view.big = Some(left(at));
                }
                Phase::WaitingForHands { .. } => {
                    view.title = "Raise both hands".to_owned();
                    view.tone = Tone::Warning;
                }
                Phase::Recording => {
                    let seconds = self.recorder.seconds();
                    view.title = format!(
                        "Recording {}:{:02}",
                        (seconds / 60.0) as u32,
                        (seconds % 60.0) as u32
                    );
                    view.tone = Tone::Recording;
                    view.detail = format!("{} · {}", self.name, self.keys_line());
                }
                Phase::Idle => {
                    if let Some((text, tone, _)) = notice {
                        view.title = text.clone();
                        view.tone = *tone;
                    } else if let Some(recorded) = &self.recorded {
                        view.title = format!("Recorded {:.1} s", recorded.take.duration);
                        view.tone = Tone::Done;
                        view.detail = "Save to keep it, or record again".to_owned();
                    } else if self.solver().is_err() {
                        view.title = "Pick a character".to_owned();
                        view.tone = Tone::Warning;
                        view.detail = "Select it in the editor's Explorer".to_owned();
                    } else {
                        view.title = "Ready".to_owned();
                        view.detail = format!("{} · {}", self.name, self.keys_line());
                    }
                }
            }
        }
        let light = |check: Check| match check {
            Check::Now | Check::Offered => Light::Seen,
            Check::Guessed => Light::Guessed,
            Check::NotNow | Check::NotOffered => Light::Off,
        };
        let offer = self.source.as_ref().and_then(Source::offer);
        let hands = offer.as_ref().is_some_and(|o| o.hand_tracking);
        view.lights = vec![
            ("Head".to_owned(), light(self.check(0, now, true))),
            ("Left hand".to_owned(), light(self.check(1, now, hands))),
            ("Right hand".to_owned(), light(self.check(2, now, hands))),
        ];
        if self.seen_now(3, now) || self.seen_now(4, now) {
            view.lights.push(("Controllers".to_owned(), Light::Seen));
        }
        if offer.as_ref().is_some_and(|o| o.body_tracking) {
            view.lights
                .push(("Body".to_owned(), light(self.check(5, now, true))));
        }
        if self.mirror {
            view.flags.push("Mirror".to_owned());
        }
        for side in HandSide::BOTH {
            if self.locks.locked[side.index()] {
                view.flags.push(format!("{} grip locked", side.name()));
            }
        }
        let holding = self.inside.controllers_at.is_some_and(|at| now - at <= 2.0);
        view.hints = if holding {
            vec![
                "A record / stop    B calibrate    X save    Y mirror".to_owned(),
                "Put the controllers down to use your hands".to_owned(),
            ]
        } else {
            vec![
                "Turn a palm toward you for the menu".to_owned(),
                "Pinch thumb and little finger: lock the other hand's grip".to_owned(),
            ]
        };
        if let Some(Ok(solver)) = self.character.as_ref().map(|c| c.solver.as_ref())
            && !self.live.is_empty()
        {
            view.figure = solver.figure(&self.live);
        }
        view
    }

    /// Which layers takes key, in words.
    fn keys_line(&self) -> String {
        let mut keys = Vec::new();
        if self.parts.body {
            keys.push("body and arms");
        }
        if self.parts.fingers {
            keys.push("fingers");
        }
        if self.parts.legs {
            keys.push("legs");
        }
        format!("Keys {}", keys.join(", "))
    }

    /// Draws what changed and hands it to the headset, when it shows the
    /// panel.
    pub(super) fn show_inside(&mut self, now: f64) {
        let Some(Source::OpenXr(headset)) = &self.source else {
            return;
        };
        if headset.status().display == Showing::Nothing {
            return;
        }
        let mut changed = false;
        if self.inside.panel_on {
            let view = self.panel_view(now);
            let stale = match &self.inside.drawn_panel {
                Some((drawn, at)) => *drawn != view && now - at >= REDRAW,
                None => true,
            };
            if stale || self.inside.shown.panel.is_none() {
                self.inside.shown.panel = Some(Arc::new(hud::draw_panel(&view)));
                self.inside.drawn_panel = Some((view, now));
                changed = true;
            }
        } else if self.inside.shown.panel.take().is_some() {
            changed = true;
        }
        match self.inside.menu.side {
            Some(side) => {
                let buttons = self.menu_items().into_iter().map(|(_, b)| b).collect();
                let view = self.inside.menu.view(buttons);
                let same = self
                    .inside
                    .drawn_menu
                    .as_ref()
                    .is_some_and(|(s, drawn)| *s == side && *drawn == view);
                if !same {
                    self.inside.shown.menu = Some((side, Arc::new(hud::draw_menu(&view))));
                    self.inside.drawn_menu = Some((side, view));
                    changed = true;
                }
            }
            None => {
                if self.inside.shown.menu.take().is_some() {
                    self.inside.drawn_menu = None;
                    changed = true;
                }
            }
        }
        if changed && let Some(Source::OpenXr(headset)) = &self.source {
            headset.show(self.inside.shown.clone());
        }
    }
}
