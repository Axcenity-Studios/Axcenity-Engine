//! The Animation tab's Mocap view (Axcenity XR, phase XR2): connect a
//! headset, see what it tracks, watch the character copy the wearer live,
//! record, and save the take with a clip of it.
//!
//! A take is solved onto the character being animated (its own skeleton,
//! roles from `anim::HumanoidMap`), so its clip plays on that character
//! without retargeting. Mirror solves a left-handed recording as a
//! right-handed take (the frames are mirrored before solving, so the take
//! file still holds them as recorded). The design: `docs/research/xr/README.md`.

use std::path::Path;
use std::sync::Arc;

use axcenity_anim::HumanoidMap;
use axcenity_assets::{Assets, BoneTransform, Model, Take, XrRecorded};
use axcenity_core::{InstanceId, Value, World};
use axcenity_xr::openxr::{ConnectError, Offer, OpenXrHeadset, Status};
use axcenity_xr::{
    Calibration, Headset, Mirror, Recorder, SolveSettings, Solver, TAKE_FRAME_RATE, TrackedFrame,
};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use super::object_preview::ObjectPreview;
use super::posing::PoseSettings;
use super::store;
use super::{Output, StudioAction, remember};
use crate::theme::{self, icons};

/// Seconds a part counts as tracked after it was last seen.
const SEEN_FOR: f64 = 0.5;
/// Seconds of countdown before recording starts.
const COUNTDOWN: f64 = 3.0;
/// Seconds both hands must be up to start recording.
const HANDS_UP_FOR: f64 = 1.0;

/// Where frames come from: the headset, or (in tests) any [`Headset`].
pub(super) enum Source {
    OpenXr(OpenXrHeadset),
    /// Any other headset: tests feed frames through one.
    #[cfg_attr(not(test), allow(dead_code))]
    Other(Box<dyn Headset>),
}

impl Source {
    fn poll(&mut self) -> Vec<TrackedFrame> {
        match self {
            Source::OpenXr(headset) => headset.poll(),
            Source::Other(headset) => headset.poll(),
        }
    }

    /// What the runtime offers, once connected.
    fn offer(&self) -> Option<Offer> {
        match self {
            Source::OpenXr(headset) => headset.offer(),
            Source::Other(headset) => {
                let info = headset.info();
                Some(Offer {
                    runtime: info.runtime,
                    system: info.system,
                    position_tracking: true,
                    hand_tracking: info.tracks.hands,
                    body_tracking: info.tracks.body,
                    ..Offer::default()
                })
            }
        }
    }

    fn status(&self) -> Status {
        match self {
            Source::OpenXr(headset) => headset.status(),
            Source::Other(_) => Status {
                state: "FOCUSED".to_owned(),
                running: true,
                focused: true,
                connected: true,
                ..Status::default()
            },
        }
    }
}

/// How a recording starts after Record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Start {
    /// A three second countdown.
    #[default]
    Countdown,
    /// Once both hands have been up in front of the headset for a second,
    /// then the countdown: for starting with the headset on.
    HandsUp,
}

/// Where recording is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Phase {
    #[default]
    Idle,
    /// Waiting for both hands; `since` when they were last both seen.
    WaitingForHands {
        since: Option<f64>,
    },
    /// Recording starts at `at`.
    Counting {
        at: f64,
    },
    Recording,
}

/// The character takes are solved onto.
struct Character {
    body: InstanceId,
    mesh: String,
    model: Arc<Model>,
    solver: Result<Solver, String>,
}

/// A take just recorded, playing on the character until it's saved or
/// thrown away.
pub(super) struct Recorded {
    frames: Vec<TrackedFrame>,
    take: Take,
    settings: SolveSettings,
    binding: Vec<Option<usize>>,
    /// When it started playing (egui seconds).
    playing_since: f64,
}

/// The Mocap view's state.
pub(super) struct Mocap {
    pub(super) source: Option<Source>,
    latest: Option<TrackedFrame>,
    /// When each part was last tracked (egui seconds): head, left hand,
    /// right hand, left controller, right controller.
    seen: [Option<f64>; 5],
    recorder: Recorder,
    pub(super) phase: Phase,
    pub(super) start: Start,
    /// Solve as the other hand: a left-handed recording as right-handed.
    pub(super) mirror: bool,
    /// The wearer's standing eye height (metres); `None` reads it from
    /// the recording.
    pub(super) eye_height: Option<f32>,
    /// Also save the take solved the other way (mirrored or not).
    pub(super) also_other_hand: bool,
    character: Option<Character>,
    /// The live preview's calibration and the mirror through where the
    /// wearer stood for it.
    calibration: Option<(Calibration, Mirror)>,
    live: Vec<BoneTransform>,
    pub(super) recorded: Option<Recorded>,
    pub(super) name: String,
    /// Clips saved here, newest last.
    pub(super) saved: Vec<String>,
    preview: ObjectPreview,
    panel_open: bool,
    /// Saved since the studio last rescanned its files.
    unscanned: bool,
}

impl Default for Mocap {
    fn default() -> Self {
        Self {
            source: None,
            latest: None,
            seen: [None; 5],
            recorder: Recorder::new(),
            phase: Phase::Idle,
            start: Start::default(),
            mirror: false,
            eye_height: None,
            also_other_hand: false,
            character: None,
            calibration: None,
            live: Vec::new(),
            recorded: None,
            name: "Take".to_owned(),
            saved: Vec::new(),
            preview: ObjectPreview::default(),
            panel_open: true,
            unscanned: false,
        }
    }
}

/// Whether `frame` has both hands tracked.
fn both_hands(frame: &TrackedFrame) -> bool {
    frame.hands.iter().all(Option::is_some)
}

impl Mocap {
    /// Connects to the headset through the system's OpenXR runtime.
    pub(super) fn connect(&mut self) {
        self.connect_to(Source::OpenXr(OpenXrHeadset::connect()));
    }

    pub(super) fn connect_to(&mut self, source: Source) {
        self.source = Some(source);
        self.latest = None;
        self.seen = [None; 5];
        self.calibration = None;
        self.phase = Phase::Idle;
    }

    pub(super) fn disconnect(&mut self) {
        if self.phase == Phase::Recording {
            self.recorder.stop();
        }
        self.phase = Phase::Idle;
        self.source = None;
        self.latest = None;
        self.calibration = None;
    }

    /// Whether frames are coming: connected and the session runs.
    pub(super) fn tracking(&self) -> bool {
        self.source.as_ref().is_some_and(|source| {
            let status = source.status();
            status.running && status.failed.is_none()
        })
    }

    fn seen_now(&self, part: usize, now: f64) -> bool {
        self.seen[part].is_some_and(|at| now - at <= SEEN_FOR)
    }

    /// Follows `body` (the animated character's skinned body): its
    /// skeleton is what takes are solved onto.
    pub(super) fn follow(&mut self, world: &World, assets: &Assets, body: Option<InstanceId>) {
        let Some(body) = body else {
            self.character = None;
            return;
        };
        let Some(mesh) = world
            .get(body)
            .and_then(|part| part.property("MeshId"))
            .and_then(Value::as_str)
            .map(str::to_owned)
        else {
            self.character = None;
            return;
        };
        if self
            .character
            .as_ref()
            .is_some_and(|c| c.body == body && c.mesh == mesh)
        {
            return;
        }
        let Some(model) = assets.model_blocking(&mesh) else {
            self.character = None;
            return;
        };
        let solver = match &model.rig {
            Some(rig) => {
                let (map, _) = HumanoidMap::for_skeleton(&rig.bones, &assets.rig_definitions());
                Solver::new(rig.as_ref().clone(), map).map_err(|err| err.to_string())
            }
            None => Err("it has no skeleton".to_owned()),
        };
        self.live = solver.as_ref().map(Solver::rest_pose).unwrap_or_default();
        self.calibration = None;
        self.recorded = None;
        self.preview.show_root(world, body);
        self.character = Some(Character {
            body,
            mesh,
            model,
            solver,
        });
    }

    /// Reads what the headset sent since the last frame, moves recording
    /// on (hands up, countdown) and poses the live preview. `now` is in
    /// seconds (egui's clock).
    pub(super) fn update(&mut self, now: f64) {
        let frames = match &mut self.source {
            Some(source) => source.poll(),
            None => Vec::new(),
        };
        for frame in &frames {
            self.recorder.push(frame);
            let parts = [
                frame.head.is_some(),
                frame.hands[0].is_some(),
                frame.hands[1].is_some(),
                frame.controllers[0].is_some(),
                frame.controllers[1].is_some(),
            ];
            for (seen, tracked) in self.seen.iter_mut().zip(parts) {
                if tracked {
                    *seen = Some(now);
                }
            }
        }
        if let Some(last) = frames.last() {
            self.latest = Some(last.clone());
        }
        match self.phase {
            Phase::WaitingForHands { since } => {
                let up = self.latest.as_ref().is_some_and(both_hands);
                let since = up.then(|| since.unwrap_or(now));
                self.phase = match since {
                    Some(since) if now - since >= HANDS_UP_FOR => Phase::Counting {
                        at: now + COUNTDOWN,
                    },
                    since => Phase::WaitingForHands { since },
                };
            }
            Phase::Counting { at } if now >= at => {
                self.recorder.start();
                self.phase = Phase::Recording;
            }
            _ => {}
        }
        self.pose_live();
    }

    /// Solves the newest frame onto the character, calibrating on it first
    /// if nothing is calibrated yet.
    fn pose_live(&mut self) {
        let (Some(frame), Some(Ok(solver))) = (
            &self.latest,
            self.character.as_ref().map(|c| c.solver.as_ref()),
        ) else {
            return;
        };
        if self.calibration.is_none() {
            self.calibration = calibrate(frame, solver, self.eye_height, self.mirror);
        }
        let Some((calibration, mirror)) = &self.calibration else {
            return;
        };
        let frame = if self.mirror {
            mirror.frame(frame)
        } else {
            frame.clone()
        };
        solver.solve(&frame, calibration, &mut self.live);
    }

    /// Lines the wearer up with the character as they stand now.
    pub(super) fn calibrate_now(&mut self) {
        self.calibration = None;
        if let Some(Ok(solver)) = self.character.as_ref().map(|c| c.solver.as_ref()) {
            self.live = solver.rest_pose();
        }
        self.pose_live();
    }

    /// Record: arms the start the settings ask for.
    pub(super) fn record(&mut self, now: f64) {
        self.recorded = None;
        self.phase = match self.start {
            Start::Countdown => Phase::Counting {
                at: now + COUNTDOWN,
            },
            Start::HandsUp => Phase::WaitingForHands { since: None },
        };
    }

    /// Stop: ends recording (or the wait for it) and solves what was
    /// recorded, which then plays on the character.
    pub(super) fn stop(&mut self, now: f64) -> Result<(), String> {
        let was = std::mem::take(&mut self.phase);
        if was != Phase::Recording {
            return Ok(());
        }
        let frames = self.recorder.stop();
        if frames.len() < 2 {
            return Err("Nothing was recorded: no frames came from the headset.".to_owned());
        }
        self.recorded = Some(self.solve(frames, now)?);
        Ok(())
    }

    fn solve(&self, frames: Vec<TrackedFrame>, now: f64) -> Result<Recorded, String> {
        let solver = self.solver()?;
        let (take, settings) = axcenity_xr::solve(
            solver,
            &self.name,
            &frames,
            self.mirror,
            self.eye_height,
            TAKE_FRAME_RATE,
        )
        .ok_or("The headset wasn't tracked in this recording, so there's nothing to solve.")?;
        let binding = take.bind(solver.rig());
        Ok(Recorded {
            frames,
            take,
            settings,
            binding,
            playing_since: now,
        })
    }

    fn solver(&self) -> Result<&Solver, String> {
        match &self.character {
            Some(character) => character
                .solver
                .as_ref()
                .map_err(|why| format!("This character can't be recorded onto: {why}.")),
            None => Err("Select a character to record onto.".to_owned()),
        }
    }

    /// Solves what was recorded again, after Mirror or eye height changed.
    pub(super) fn resolve(&mut self, now: f64) {
        if let Some(recorded) = self.recorded.take() {
            let frames = recorded.frames.clone();
            self.recorded = self.solve(frames, now).ok().or(Some(recorded));
        }
    }

    /// Throws the recorded take away.
    pub(super) fn discard(&mut self) {
        self.recorded = None;
    }

    /// Saves what was recorded as a take file and a clip of it (and the
    /// other hand's, if asked), as one undo step for the clips. Returns
    /// the clips' paths.
    pub(super) fn save(
        &mut self,
        project: &Path,
        actions: &mut Vec<StudioAction>,
    ) -> Result<Vec<String>, String> {
        let recorded = self.recorded.as_ref().ok_or("Nothing is recorded yet.")?;
        let name = store::check_name(&self.name)?;
        let solver = self.solver()?;
        let offer = self.source.as_ref().and_then(Source::offer);
        let recorded_by = XrRecorded {
            runtime: offer
                .as_ref()
                .map(|o| o.runtime.clone())
                .unwrap_or_default(),
            system: offer.map(|o| o.system).unwrap_or_default(),
            target: self
                .character
                .as_ref()
                .map(|c| c.mesh.clone())
                .unwrap_or_default(),
        };
        let mut takes = vec![(name.clone(), recorded.take.clone(), recorded.settings)];
        if self.also_other_hand {
            let other = !recorded.settings.mirrored;
            let (take, settings) = axcenity_xr::solve(
                solver,
                &name,
                &recorded.frames,
                other,
                self.eye_height,
                TAKE_FRAME_RATE,
            )
            .ok_or("The other hand's take couldn't be solved.")?;
            let suffix = if other { "mirrored" } else { "as recorded" };
            takes.push((format!("{name} {suffix}"), take, settings));
        }
        let mut files = Vec::new();
        let mut clips = Vec::new();
        for (name, take, settings) in takes {
            let mut file =
                axcenity_xr::take_file(take, &recorded.frames, recorded_by.clone(), &settings);
            let (_, written) = store::save_mocap(project, &name, &mut file)
                .map_err(|err| format!("Could not save the take: {err}"))?;
            clips.push(written.path.clone());
            files.extend(written.files);
        }
        remember(actions, format!("Record {name}"), files, None);
        self.saved.extend(clips.iter().cloned());
        self.unscanned = true;
        self.recorded = None;
        Ok(clips)
    }

    /// Whether a save happened since the last call: the studio's file
    /// lists need a rescan.
    pub(super) fn saved_since_scan(&mut self) -> bool {
        std::mem::take(&mut self.unscanned)
    }

    /// The pose to show: the recorded take playing, else the live pose.
    fn shown_pose(&self, now: f64) -> Option<(Arc<Model>, Vec<BoneTransform>)> {
        let character = self.character.as_ref()?;
        let solver = character.solver.as_ref().ok()?;
        let pose = match &self.recorded {
            Some(recorded) => {
                let duration = f64::from(recorded.take.duration.max(1e-3));
                let time = (now - recorded.playing_since).rem_euclid(duration) as f32;
                let mut pose = solver.rest_pose();
                recorded
                    .take
                    .sample(time, &recorded.binding, solver.rig(), &mut pose);
                pose
            }
            None if self.live.is_empty() => solver.rest_pose(),
            None => self.live.clone(),
        };
        Some((character.model.clone(), pose))
    }

    /// The bones the preview shows now (for tests).
    #[cfg(test)]
    pub(super) fn pose_now(&self, now: f64) -> Option<Vec<BoneTransform>> {
        self.shown_pose(now).map(|(_, pose)| pose)
    }

    #[cfg(test)]
    pub(super) fn solver_rig(&self) -> Option<&axcenity_assets::Rig> {
        Some(self.solver().ok()?.rig())
    }

    /// Draws the view: the panel (headset, recording, saving) and the
    /// preview. `character` is the animated character's body.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn show(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        assets: &Assets,
        render_state: Option<&RenderState>,
        world: &World,
        character: Option<InstanceId>,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) -> Option<String> {
        let now = ui.input(|i| i.time);
        self.follow(world, assets, character);
        self.update(now);
        if self.source.is_some() {
            // Tracking moves the preview every frame.
            ui.ctx().request_repaint();
        }
        let mut open_clip = None;
        let mut panel_open = self.panel_open;
        crate::panels::panel(
            ui,
            crate::panels::Edge::Left,
            "mocap panel",
            &mut panel_open,
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("mocap panel scroll")
                    .show(ui, |ui| {
                        self.headset_section(ui, now);
                        ui.separator();
                        open_clip = self.record_section(ui, project, now, output, actions);
                    });
            },
        );
        self.panel_open = panel_open;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let skeleton = self.shown_pose(now);
                self.preview.pose_bones(skeleton);
                let settings = PoseSettings {
                    show_controls: false,
                    ..PoseSettings::default()
                };
                let height = ui.available_height();
                // The preview is for watching: clicks and drags only turn the view.
                let _ = self
                    .preview
                    .show_ui(ui, render_state, assets, &[], height, &settings);
                self.overlay(ui, rect, now);
            });
        open_clip
    }

    /// Big text over the preview: the countdown, "raise both hands", or
    /// the recording light and time.
    fn overlay(&self, ui: &egui::Ui, rect: egui::Rect, now: f64) {
        let palette = theme::palette(ui.ctx());
        let (text, color) = match self.phase {
            Phase::Idle if self.recorded.is_some() => (
                format!("{} Playing the recording", icons::PLAY),
                palette.text,
            ),
            Phase::Idle => return,
            Phase::WaitingForHands { .. } => (
                format!("{} Raise both hands to start", icons::HAND_WAVING),
                palette.text,
            ),
            Phase::Counting { at } => (format!("{:.0}", (at - now).ceil().max(1.0)), palette.text),
            Phase::Recording => (
                format!("{} REC {:.1} s", icons::RECORD, self.recorder.seconds()),
                palette.error,
            ),
        };
        let at = rect.center_top() + egui::vec2(0.0, theme::space::L * 2.0);
        ui.painter().text(
            at,
            egui::Align2::CENTER_TOP,
            text,
            egui::FontId::proportional(theme::type_scale::TITLE * 1.5),
            color,
        );
    }

    /// Connect, what the runtime is and what it tracks now.
    fn headset_section(&mut self, ui: &mut egui::Ui, now: f64) {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Headset", icons::VIRTUAL_REALITY));
        let Some(source) = &self.source else {
            ui.label(
                "Connect a VR headset to record the motion of your head, hands and fingers onto this character.",
            );
            ui.weak(
                "Start your headset's OpenXR runtime first (WiVRn or Monado on Linux) and connect the headset to it.",
            );
            if ui
                .button(format!("{} Connect headset", icons::PLUGS_CONNECTED))
                .clicked()
            {
                self.connect();
            }
            return;
        };
        let status = source.status();
        let offer = source.offer();
        let mut disconnect = false;
        let mut retry = false;
        if let Some(failed) = &status.failed {
            ui.colored_label(
                palette.error,
                format!("{} {}", icons::WARNING_CIRCLE, advice(failed)),
            );
            ui.horizontal_wrapped(|ui| {
                retry = ui.button("Try again").clicked();
                disconnect = ui.button("Close").clicked();
            });
        } else if let Some(offer) = &offer {
            ui.label(egui::RichText::new(&offer.system).strong());
            ui.weak(format!(
                "through {} {}",
                offer.runtime, offer.runtime_version
            ));
            let state = if status.focused {
                "Tracking"
            } else if status.running {
                "Running (not focused: controllers may not report)"
            } else {
                "Waiting for the headset to start the session"
            };
            ui.weak(state);
            ui.add_space(theme::space::S);
            let hands = offer.hand_tracking;
            let rows: [(&str, Check); 6] = [
                ("Head", self.check(0, now, true)),
                ("Left hand", self.check(1, now, hands)),
                ("Right hand", self.check(2, now, hands)),
                ("Fingers (26 joints a hand)", Check::from_offer(hands)),
                (
                    "Controllers",
                    if self.seen_now(3, now) || self.seen_now(4, now) {
                        Check::Now
                    } else {
                        Check::NotNow
                    },
                ),
                (
                    "Body tracking (not used yet)",
                    Check::from_offer(offer.body_tracking),
                ),
            ];
            for (label, check) in rows {
                check.row(ui, label);
            }
            if !hands {
                ui.weak("This runtime has no hand tracking: turn it on in the headset's settings.");
            }
            disconnect = ui.button(format!("{} Disconnect", icons::PLUGS)).clicked();
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Connecting…");
            });
            ui.weak("WiVRn answers once the headset has joined it: open WiVRn on the headset.");
            disconnect = ui.button("Cancel").clicked();
        }
        if retry {
            self.connect();
        } else if disconnect {
            self.disconnect();
        }
    }

    fn check(&self, part: usize, now: f64, offered: bool) -> Check {
        if !offered {
            Check::NotOffered
        } else if self.seen_now(part, now) {
            Check::Now
        } else {
            Check::NotNow
        }
    }

    /// The character, calibration, Mirror, how to start, Record and Stop,
    /// then the recorded take's name and Save. Returns a clip to open.
    fn record_section(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) -> Option<String> {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Record", icons::RECORD));
        match &self.character {
            None => {
                ui.weak("Select a character (or its body) in the Explorer to record onto it.");
            }
            Some(character) => {
                if let Err(why) = &character.solver {
                    ui.colored_label(
                        palette.warning,
                        format!("This character can't be recorded onto: {why}."),
                    );
                }
            }
        }
        let mut changed = false;
        changed |= ui
            .checkbox(&mut self.mirror, "Mirror (left-handed to right-handed)")
            .on_hover_text(
                "Flips the recording left to right before it goes onto the character: what your left hand did, its right hand does. The take file keeps your recording as made.",
            )
            .changed();
        let mut auto = self.eye_height.is_none();
        ui.horizontal_wrapped(|ui| {
            ui.label("Eye height");
            if ui
                .checkbox(&mut auto, "From the recording")
                .on_hover_text("Sizes you to the character by how high your eyes are when you stand. Untick to type it in.")
                .changed()
            {
                self.eye_height = if auto { None } else { Some(1.6) };
                changed = true;
            }
            if let Some(height) = &mut self.eye_height {
                changed |= ui
                    .add(egui::DragValue::new(height).range(0.5..=2.5).speed(0.01).suffix(" m"))
                    .changed();
            }
        });
        if changed {
            self.calibration = None;
            self.resolve(now);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Start");
            ui.radio_value(&mut self.start, Start::Countdown, "After 3 s");
            ui.radio_value(&mut self.start, Start::HandsUp, "When both hands are up");
        });
        let can_record = self.tracking() && self.solver().is_ok();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.tracking() && self.character.is_some(),
                    egui::Button::new(format!("{} Calibrate", icons::PERSON)),
                )
                .on_hover_text(
                    "Stand straight and look ahead, then press: lines you up with the character",
                )
                .clicked()
            {
                self.calibrate_now();
            }
            match self.phase {
                Phase::Idle => {
                    if ui
                        .add_enabled(
                            can_record,
                            egui::Button::new(
                                egui::RichText::new(format!("{} Record", icons::RECORD))
                                    .color(palette.error),
                            ),
                        )
                        .clicked()
                    {
                        self.record(now);
                    }
                }
                Phase::Recording => {
                    if ui.button(format!("{} Stop", icons::STOP)).clicked()
                        && let Err(why) = self.stop(now)
                    {
                        output.warning(why);
                    }
                }
                Phase::WaitingForHands { .. } | Phase::Counting { .. } => {
                    if ui.button("Cancel").clicked() {
                        self.phase = Phase::Idle;
                    }
                }
            }
        });
        if !can_record && self.phase == Phase::Idle && self.source.is_none() {
            ui.weak("Connect a headset to record.");
        }
        let mut open = None;
        if let Some(recorded) = &self.recorded {
            ui.add_space(theme::space::S);
            ui.label(format!(
                "Recorded {:.1} s{}. It plays on the character until you save it.",
                recorded.take.duration,
                if recorded.settings.mirrored {
                    ", mirrored"
                } else {
                    ""
                }
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(140.0));
            });
            ui.checkbox(
                &mut self.also_other_hand,
                if self.mirror {
                    "Also save it as recorded"
                } else {
                    "Also save it mirrored"
                },
            );
            let mut save = false;
            let mut discard = false;
            ui.horizontal_wrapped(|ui| {
                save = ui.button(format!("{} Save", icons::FLOPPY_DISK)).clicked();
                discard = ui.button(format!("{} Discard", icons::TRASH)).clicked();
            });
            if save {
                match self.save(project, actions) {
                    Ok(clips) => {
                        output.info(format!("Saved the recording as {}.", clips.join(" and ")));
                    }
                    Err(why) => output.error(why),
                }
            }
            if discard {
                self.discard();
            }
        }
        if !self.saved.is_empty() {
            ui.add_space(theme::space::S);
            ui.weak("Saved here (open one to trim or key it):");
            for path in self.saved.iter().rev() {
                let name = axcenity_anim::files::clip_name(path);
                if ui.link(format!("{} {name}", icons::FILM_STRIP)).clicked() {
                    open = Some(path.clone());
                }
            }
        }
        open
    }
}

/// Calibration on `frame` (its head's height, or `eye_height`), and the
/// mirror through where the wearer stands.
fn calibrate(
    frame: &TrackedFrame,
    solver: &Solver,
    eye_height: Option<f32>,
    mirrored: bool,
) -> Option<(Calibration, Mirror)> {
    let mirror = Mirror::facing(frame)?;
    let frame = if mirrored {
        mirror.frame(frame)
    } else {
        frame.clone()
    };
    let height = eye_height.unwrap_or(frame.head?.position.y);
    Some((Calibration::standing_at(&frame, solver, height)?, mirror))
}

/// What to do about a connection that failed, in a sentence.
fn advice(failed: &ConnectError) -> String {
    let text = failed.to_string();
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// One row of the headset check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// Tracked now.
    Now,
    /// Offered, not tracked at this moment.
    NotNow,
    NotOffered,
    /// Offered (nothing to see live).
    Offered,
}

impl Check {
    fn from_offer(offered: bool) -> Self {
        if offered {
            Check::Offered
        } else {
            Check::NotOffered
        }
    }

    fn row(self, ui: &mut egui::Ui, label: &str) {
        let palette = theme::palette(ui.ctx());
        let (icon, color, note) = match self {
            Check::Now => (icons::CHECK_CIRCLE, palette.success, "tracked"),
            Check::Offered => (icons::CHECK_CIRCLE, palette.success, "supported"),
            Check::NotNow => (icons::CIRCLE, palette.text_muted, "not seen"),
            Check::NotOffered => (icons::MINUS_CIRCLE, palette.text_muted, "not supported"),
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icon).color(color));
            ui.label(label);
            ui.weak(note);
        });
    }
}
