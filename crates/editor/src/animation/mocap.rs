//! The Animation tab's Mocap view (Axcenity XR, phase XR2): connect a
//! headset, see what it tracks, watch the character copy the wearer live,
//! record, and save the take with a clip of it.
//!
//! A take is solved onto the character being animated (its own skeleton,
//! roles from `anim::HumanoidMap`), so its clip plays on that character
//! without retargeting. Mirror solves a left-handed recording as a
//! right-handed take (the frames are mirrored before solving, so the take
//! file still holds them as recorded). Grip locks ([`hands`]) hold a hand
//! or chosen fingers in a captured shape; after a recording, the panel
//! shows where a hand was lost and blended over. Inside the headset a
//! status panel and a wrist menu show, and controller buttons and the menu
//! work the recorder ([`inside`]). The design:
//! `docs/research/xr/README.md`. Its Face camera source records a face
//! from a webcam instead ([`face`]).

mod body;
pub(super) mod face;
mod hands;
mod inside;
mod pictures;

use axcenity_locale::tr;
use std::path::Path;
use std::sync::Arc;

use axcenity_anim::HumanoidMap;
use axcenity_assets::{Assets, BoneTransform, Model, Take, XrRecorded};
use axcenity_core::{InstanceId, Value, World};
use axcenity_xr::hands::fingers;
use axcenity_xr::openxr::{ConnectError, Offer, OpenXrHeadset, Options, Showing, Status};
use axcenity_xr::{
    ALL_JOINTS, Calibration, Gap, GripLock, HandSide, Headset, Limb, LimbLock, Mirror, Parts,
    Recorder, SolveOptions, SolveSettings, Solver, TAKE_FRAME_RATE, TrackedFrame,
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
                    full_body_tracking: info.tracks.body,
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
    pub(super) take: Take,
    pub(super) settings: SolveSettings,
    pub(super) binding: Vec<Option<usize>>,
    /// When it started playing (egui seconds).
    playing_since: f64,
}

/// What the Mocap view records from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Kind {
    /// A VR headset: head, hands, fingers and body.
    #[default]
    Headset,
    /// A webcam: the face and head.
    FaceCamera,
}

/// The Mocap view's state.
pub(super) struct Mocap {
    pub(super) kind: Kind,
    pub(super) face: face::FaceMocap,
    pub(super) source: Option<Source>,
    /// A game is being played in the headset (Play ▸ VR Headset), which
    /// one program can use for one thing at a time: no connecting here
    /// until it stops.
    pub(super) lent: bool,
    latest: Option<TrackedFrame>,
    /// When each part was last tracked (egui seconds): head, left hand,
    /// right hand, left controller, right controller, body, legs. A hand
    /// counts only when the headset really sees it.
    seen: [Option<f64>; 7],
    /// When each hand was last reported but only guessed (out of view).
    guessed: [Option<f64>; 2],
    pub(super) locks: hands::HandLocks,
    pub(super) limb_locks: body::LimbLocks,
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
    /// Which layers takes key: the body and arms, the fingers, or both.
    pub(super) parts: Parts,
    /// The name a captured grip is saved to the pose library under.
    pub(super) grip_name: String,
    character: Option<Character>,
    /// The live preview's calibration and the mirror through where the
    /// wearer stood for it.
    calibration: Option<(Calibration, Mirror)>,
    /// The live calibration's hand scale is measured, not the body's.
    hands_sized: bool,
    live: Vec<BoneTransform>,
    pub(super) recorded: Option<Recorded>,
    pub(super) name: String,
    /// Clips saved here, newest last.
    pub(super) saved: Vec<String>,
    preview: ObjectPreview,
    panel_open: bool,
    /// Saved since the studio last rescanned its files.
    unscanned: bool,
    /// Show the status panel and wrist menu in the headset (set before
    /// connecting).
    pub(super) display: bool,
    inside: inside::Inside,
    /// The character drawn for the headset's panel.
    pictures: pictures::Pictures,
}

impl Default for Mocap {
    fn default() -> Self {
        Self {
            kind: Kind::Headset,
            face: face::FaceMocap::default(),
            source: None,
            lent: false,
            latest: None,
            seen: [None; 7],
            guessed: [None; 2],
            locks: hands::HandLocks::default(),
            limb_locks: body::LimbLocks::default(),
            recorder: Recorder::new(),
            phase: Phase::Idle,
            start: Start::default(),
            mirror: false,
            eye_height: None,
            also_other_hand: false,
            parts: Parts::default(),
            grip_name: "Grip".to_owned(),
            character: None,
            calibration: None,
            hands_sized: false,
            live: Vec::new(),
            recorded: None,
            name: "Take".to_owned(),
            saved: Vec::new(),
            preview: ObjectPreview::default(),
            panel_open: true,
            unscanned: false,
            display: true,
            inside: inside::Inside::default(),
            pictures: pictures::Pictures::default(),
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
        self.connect_to(Source::OpenXr(OpenXrHeadset::connect_with(Options {
            display: self.display,
        })));
    }

    pub(super) fn connect_to(&mut self, source: Source) {
        self.source = Some(source);
        self.latest = None;
        self.seen = [None; 7];
        self.calibration = None;
        self.phase = Phase::Idle;
        self.inside = inside::Inside::keeping(&self.inside);
    }

    pub(super) fn disconnect(&mut self) {
        if self.phase == Phase::Recording {
            self.recorder.stop();
            self.locks.cancel();
            self.limb_locks.cancel();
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
            let seen = |s: usize| frame.hands[s].is_some_and(|hand| hand.trusted(ALL_JOINTS));
            let parts = [
                frame.head.is_some(),
                seen(0),
                seen(1),
                frame.controllers[0].is_some(),
                frame.controllers[1].is_some(),
                frame.body.is_some(),
                frame.body.is_some_and(|body| body.has_legs()),
            ];
            for (seen, tracked) in self.seen.iter_mut().zip(parts) {
                if tracked {
                    *seen = Some(now);
                }
            }
            for s in 0..2 {
                if frame.hands[s].is_some() && !seen(s) {
                    self.guessed[s] = Some(now);
                }
            }
        }
        if let Some(last) = frames.last() {
            self.latest = Some(last.clone());
            if let Some(side) = self.locks.gesture(last, now) {
                // A failed pinch lock (the hand never seen) just doesn't lock.
                if let Ok(locked) = self.toggle_lock(side) {
                    self.inside.lock_notice(side, locked, now);
                }
            }
        }
        self.read_commands(&frames, now);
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
                self.locks.start_recording();
                self.limb_locks.start_recording();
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
            self.hands_sized = false;
        }
        // Size the hands from the first hand seen whole, so hands that
        // meet on the wearer meet on the character.
        if !self.hands_sized
            && let Some((calibration, _)) = &mut self.calibration
            && let Some(scale) = axcenity_xr::hand_scale(solver, std::slice::from_ref(frame))
        {
            // Sized by eye height from the first frame, the wearer may have
            // been seated or the floor off: the hands say how big they are.
            if self.eye_height.is_none() {
                calibration.size_by_hands(solver, scale);
            } else {
                calibration.hand_scale = scale;
            }
            self.hands_sized = true;
        }
        let Some((calibration, mirror)) = &self.calibration else {
            return;
        };
        let mut frame = frame.clone();
        self.locks.apply(&mut frame);
        self.limb_locks.apply(&mut frame);
        if self.mirror {
            frame = mirror.frame(&frame);
        }
        solver.solve(&frame, calibration, &mut self.live);
    }

    /// The take's time now, while recording.
    fn take_time(&self) -> Option<f64> {
        (self.phase == Phase::Recording).then(|| self.recorder.seconds())
    }

    /// Locks or unlocks `side` (the wearer's own hand).
    pub(super) fn toggle_lock(&mut self, side: HandSide) -> Result<bool, String> {
        let at = self.take_time();
        self.locks.toggle(side, self.latest.as_ref(), at)
    }

    /// Locks or unlocks `limb` (the wearer's own).
    pub(super) fn toggle_limb(&mut self, limb: Limb) -> Result<bool, String> {
        let at = self.take_time();
        self.limb_locks.toggle(limb, self.latest.as_ref(), at)
    }

    /// Changes which fingers `side`'s lock holds.
    pub(super) fn set_lock_fingers(&mut self, side: HandSide, mask: u8) {
        let at = self.take_time();
        self.locks.set_fingers(side, mask, at);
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
        let end = self.recorder.seconds();
        let frames = self.recorder.stop();
        let locks = self.locks.finish(end);
        let limb_locks = self.limb_locks.finish(end);
        if frames.len() < 2 {
            return Err(tr("Nothing was recorded: no frames came from the headset.").to_owned());
        }
        self.recorded = Some(self.solve(frames, (locks, limb_locks), now)?);
        Ok(())
    }

    fn options(&self, mirrored: bool, (locks, limb_locks): Locks) -> SolveOptions {
        SolveOptions {
            mirrored,
            eye_height: self.eye_height,
            locks,
            limb_locks,
            parts: self.parts,
        }
    }

    fn solve(&self, frames: Vec<TrackedFrame>, locks: Locks, now: f64) -> Result<Recorded, String> {
        let solver = self.solver()?;
        let (take, settings) = axcenity_xr::solve(
            solver,
            &self.name,
            &frames,
            &self.options(self.mirror, locks),
            TAKE_FRAME_RATE,
        )
        .ok_or(tr(
            "The headset wasn't tracked in this recording, so there's nothing to solve.",
        ))?;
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
            None => Err(tr("Select a character to record onto.").to_owned()),
        }
    }

    /// Solves what was recorded again, after Mirror or eye height changed.
    pub(super) fn resolve(&mut self, now: f64) {
        if let Some(recorded) = self.recorded.take() {
            let frames = recorded.frames.clone();
            let locks = locks_of(&recorded.settings);
            self.recorded = self.solve(frames, locks, now).ok().or(Some(recorded));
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
        let recorded = self
            .recorded
            .as_ref()
            .ok_or(tr("Nothing is recorded yet."))?;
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
        let mut takes = vec![(
            name.clone(),
            recorded.take.clone(),
            recorded.settings.clone(),
        )];
        if self.also_other_hand {
            let other = !recorded.settings.mirrored;
            let (take, settings) = axcenity_xr::solve(
                solver,
                &name,
                &recorded.frames,
                &self.options(other, locks_of(&recorded.settings)),
                TAKE_FRAME_RATE,
            )
            .ok_or(tr("The other hand's take couldn't be solved."))?;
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

    /// Saves `side`'s captured grip (the wearer's own hand) to the pose
    /// library as the character's finger bones, as one undo step. Returns
    /// the pose's path.
    pub(super) fn save_grip(
        &mut self,
        project: &Path,
        side: HandSide,
        name: &str,
        actions: &mut Vec<StudioAction>,
    ) -> Result<String, String> {
        let name = store::check_name(name)?;
        let shape = self.locks.shapes[side.index()].ok_or_else(|| {
            format!(
                "Lock your {} hand once to capture its grip first.",
                side.name().to_lowercase()
            )
        })?;
        let solver = self.solver()?;
        // The grip on the wrist where it is now (or anywhere: the fingers
        // are measured from the hand), solved onto the character.
        let mut frame = self.latest.clone().unwrap_or_default();
        let wrist = frame.hands[side.index()]
            .map(|hand| *hand.joint(axcenity_xr::HandJoint::Wrist))
            .unwrap_or_default();
        frame.hands = [None, None];
        frame.hands[side.index()] = Some(axcenity_xr::Hand::new(shape.on(&wrist)));
        let calibration = self
            .calibration
            .map_or(Calibration::IDENTITY, |(calibration, _)| calibration);
        let (frame, character_side) = match &self.calibration {
            Some((_, mirror)) if self.mirror => (mirror.frame(&frame), side.other()),
            _ => (frame, side),
        };
        let mut pose = solver.rest_pose();
        solver.solve(&frame, &calibration, &mut pose);
        let fingers = solver.finger_bones(character_side);
        if fingers.is_empty() {
            return Err(tr("This character has no finger bones for the grip.").to_owned());
        }
        let clip = super::posing::library::NamedPose::take(solver.rig(), &pose, &fingers).to_clip();
        let written = store::save_hand_pose(project, &name, &clip)
            .map_err(|err| format!("Could not save the grip: {err}"))?;
        let path = written.path.clone();
        remember(actions, format!("Save grip {name}"), written.files, None);
        self.unscanned = true;
        Ok(path)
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

    /// What the preview draws now, posed (for tests).
    #[cfg(test)]
    pub(super) fn preview_poses(&mut self, assets: &Assets) -> axcenity_scene::Poses {
        self.preview.staged(assets)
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
        if self.kind == Kind::FaceCamera {
            return self.show_face(ui, project, assets, render_state, now, output, actions);
        }
        self.update(now);
        self.run_commands(project, now, output, actions);
        if self.source.is_some() {
            // Tracking moves the preview every frame.
            ui.ctx().request_repaint();
        }
        // `[` and `]` lock and unlock the left and right hand.
        if !ui.ctx().egui_wants_keyboard_input() {
            for (key, side) in [
                (egui::Key::OpenBracket, HandSide::Left),
                (egui::Key::CloseBracket, HandSide::Right),
            ] {
                if ui.input(|i| i.key_pressed(key))
                    && let Err(why) = self.toggle_lock(side)
                {
                    output.warning(why);
                }
            }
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
                        self.kind_choice(ui);
                        self.headset_section(ui, now);
                        ui.separator();
                        open_clip = self.record_section(ui, project, now, output, actions);
                        ui.separator();
                        self.hands_section(ui, project, now, output, actions);
                        self.limbs_section(ui, output);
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
                self.preview.pose_face(None);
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
                self.lock_overlay(ui, rect);
            });
        // After the preview, so the headset's pictures show this frame's
        // pose.
        self.draw_pictures(assets, render_state, now);
        self.show_inside(now);
        open_clip
    }

    /// Headset or Face camera, over the panel.
    fn kind_choice(&mut self, ui: &mut egui::Ui) {
        let before = self.kind;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(
                &mut self.kind,
                Kind::Headset,
                format!("{} Headset", icons::VIRTUAL_REALITY),
            );
            ui.selectable_value(
                &mut self.kind,
                Kind::FaceCamera,
                format!("{} Face camera", icons::WEBCAM),
            );
        });
        if self.kind != before {
            match self.kind {
                Kind::FaceCamera => {
                    self.disconnect();
                    self.face.open();
                }
                Kind::Headset => self.face.stop(),
            }
        }
        ui.separator();
    }

    /// The view with the face camera: its panel, and the character copying
    /// the face.
    #[allow(clippy::too_many_arguments)]
    fn show_face(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        assets: &Assets,
        render_state: Option<&RenderState>,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) -> Option<String> {
        self.face.update(now);
        if self.face.filming() || self.face.recorded.is_some() {
            ui.ctx().request_repaint();
        }
        let mut open_clip = None;
        let mut panel_open = self.panel_open;
        let rig = self.character.as_ref().and_then(|c| c.model.rig.clone());
        let has_character = self.character.is_some();
        let saved_before = self.face.saved.len();
        crate::panels::panel(
            ui,
            crate::panels::Edge::Left,
            "mocap panel",
            &mut panel_open,
            |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("mocap panel scroll")
                    .show(ui, |ui| {
                        self.kind_choice(ui);
                        if self.kind == Kind::FaceCamera {
                            open_clip = self.face.panel(
                                ui,
                                project,
                                rig.as_deref(),
                                has_character,
                                now,
                                output,
                                actions,
                            );
                        }
                    });
            },
        );
        self.panel_open = panel_open;
        if self.face.saved.len() != saved_before {
            self.unscanned = true;
        }
        let shown = self.character.as_ref().and_then(|character| {
            let (pose, controls) =
                self.face
                    .shown(&character.mesh, &character.model, assets, now)?;
            Some((character.model.clone(), pose, controls))
        });
        match shown {
            Some((model, pose, controls)) => {
                self.preview.pose_bones(Some((model, pose)));
                self.preview.pose_face(Some(controls));
            }
            None => {
                self.preview.pose_bones(None);
                self.preview.pose_face(None);
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let settings = PoseSettings {
                    show_controls: false,
                    ..PoseSettings::default()
                };
                let height = ui.available_height();
                let _ = self
                    .preview
                    .show_ui(ui, render_state, assets, &[], height, &settings);
                self.face.frame(&mut self.preview);
                self.face.overlay(ui, rect, now);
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

    /// Which hands are locked, over the preview's bottom edge.
    fn lock_overlay(&self, ui: &egui::Ui, rect: egui::Rect) {
        let locked: Vec<&str> = HandSide::BOTH
            .into_iter()
            .filter(|side| self.locks.locked[side.index()])
            .map(|side| side.name())
            .collect();
        if locked.is_empty() || self.recorded.is_some() {
            return;
        }
        let palette = theme::palette(ui.ctx());
        ui.painter().text(
            rect.center_bottom() - egui::vec2(0.0, theme::space::L * 2.0),
            egui::Align2::CENTER_BOTTOM,
            format!("{} {} grip locked", icons::LOCK, locked.join(" and ")),
            egui::FontId::proportional(theme::type_scale::TITLE),
            palette.warning,
        );
    }

    /// Connect, what the runtime is and what it tracks now.
    fn headset_section(&mut self, ui: &mut egui::Ui, now: f64) {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Headset", icons::VIRTUAL_REALITY));
        let Some(source) = &self.source else {
            ui.label(
                tr("Connect a VR headset to record the motion of your head, hands and fingers onto this character."),
            );
            ui.weak(
                tr("Start your headset's OpenXR runtime first (WiVRn or Monado on Linux) and connect the headset to it."),
            );
            ui.checkbox(&mut self.display, tr("Show status in the headset"))
                .on_hover_text(tr("A panel floats ahead of you with what's tracked, the countdown and the recording time, and a menu shows over a palm turned toward you. Off, the headset shows its own home while you record."));
            if self.lent {
                ui.weak(
                    tr("A game is being played in the headset (Play › VR Headset). Stop it to connect here."),
                );
            }
            if ui
                .add_enabled(
                    !self.lent,
                    egui::Button::new(format!("{} Connect headset", icons::PLUGS_CONNECTED)),
                )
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
                retry = ui.button(tr("Try again")).clicked();
                disconnect = ui.button(tr("Close")).clicked();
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
                tr("Running (not focused: controllers may not report)")
            } else {
                tr("Waiting for the headset to start the session")
            };
            ui.weak(state);
            ui.add_space(theme::space::S);
            let hands = offer.hand_tracking;
            let rows: [(&str, Check); 7] = [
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
                    "Body (torso and arms)",
                    self.check(5, now, offer.body_tracking),
                ),
                (
                    "Legs (estimated by the headset)",
                    self.check(6, now, offer.full_body_tracking),
                ),
            ];
            for (label, check) in rows {
                check.row(ui, label);
            }
            if !hands {
                ui.weak(tr(
                    "This runtime has no hand tracking: turn it on in the headset's settings.",
                ));
            }
            ui.add_space(theme::space::S);
            match status.display {
                Showing::OverRoom => {
                    ui.weak(tr("In the headset: a status panel over your room, a menu over a palm turned toward you."));
                }
                Showing::OverBlack => {
                    ui.weak(tr("In the headset: a status panel over black (this runtime shows no room behind it), a menu over a palm turned toward you."));
                }
                Showing::Nothing => {
                    let why = status
                        .display_note
                        .as_deref()
                        .map(|note| format!(" ({note})"))
                        .unwrap_or_default();
                    if self.display {
                        ui.weak(format!("Nothing shows in the headset{why}."));
                    }
                }
            }
            ui.weak(tr(
                "Controllers: A record or stop, B calibrate, X save, Y mirror.",
            ));
            disconnect = ui.button(format!("{} Disconnect", icons::PLUGS)).clicked();
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Connecting…"));
            });
            ui.weak(tr(
                "WiVRn answers once the headset has joined it: open WiVRn on the headset.",
            ));
            disconnect = ui.button(tr("Cancel")).clicked();
        }
        if retry {
            self.connect();
        } else if disconnect {
            self.disconnect();
        }
    }

    /// Grip locks: each hand's Lock button and which fingers it holds.
    fn hands_section(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Grip lock", icons::HAND_GRABBING));
        ui.weak(
            tr("Keeps a hand's grip while the headset can't see it (around a pistol grip, behind your back). The wrist keeps moving."),
        )
        .on_hover_text(tr("Lock with the button, [ and ], or by pinching the other hand's thumb and little finger for half a second. Locking captures the hand's shape as it is (or keeps the last one if it's out of view). The take keeps when each lock held."));
        ui.weak(tr(
            "Keys [ and ]; or pinch the other hand's thumb and little finger.",
        ));
        for side in HandSide::BOTH {
            let s = side.index();
            let locked = self.locks.locked[s];
            ui.add_space(theme::space::XS);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Your {} hand", side.name().to_lowercase()));
                let button = if locked {
                    egui::Button::new(
                        egui::RichText::new(format!("{} Unlock", icons::LOCK)).color(palette.warning),
                    )
                } else {
                    egui::Button::new(format!("{} Lock grip", icons::LOCK_OPEN))
                };
                if ui
                    .add_enabled(self.source.is_some(), button)
                    .on_hover_text(if locked {
                        tr("Let the headset move these fingers again")
                    } else {
                        tr("Captures the hand's shape now (or the last one captured if it's out of view) and holds it")
                    })
                    .clicked()
                    && let Err(why) = self.toggle_lock(side)
                {
                    output.warning(why);
                }
                if let Some(progress) = self.locks.pinching(side.other(), now) {
                    ui.weak(format!("pinch {:.0} %", progress * 100.0));
                } else if !locked && self.locks.shapes[s].is_some() {
                    ui.weak(tr("grip captured"));
                }
            });
            let mut mask = self.locks.fingers[s];
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = theme::space::XS;
                if ui
                    .selectable_label(mask == fingers::ALL, tr("Whole hand"))
                    .clicked()
                {
                    mask = fingers::ALL;
                }
                for (bit, name) in fingers::NAMED {
                    let on = mask != fingers::ALL && mask & bit != 0;
                    if ui.selectable_label(on, name).clicked() {
                        mask = if mask == fingers::ALL {
                            bit
                        } else {
                            mask ^ bit
                        };
                    }
                }
            });
            if mask != 0 && mask != self.locks.fingers[s] {
                self.set_lock_fingers(side, mask);
            }
        }
        // A captured grip goes to the pose library as the character's
        // finger bones, to put on any clip from the Pose section.
        if self.locks.shapes.iter().any(Option::is_some) {
            ui.add_space(theme::space::XS);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Save grip as"));
                ui.add(egui::TextEdit::singleline(&mut self.grip_name).desired_width(100.0));
                for side in HandSide::BOTH {
                    if self.locks.shapes[side.index()].is_none() {
                        continue;
                    }
                    if ui
                        .button(format!("{} {}", icons::FLOPPY_DISK, side.name()))
                        .on_hover_text(tr(
                            "Keep this hand's captured grip in the pose library (Poses/Hands)",
                        ))
                        .clicked()
                    {
                        let name = self.grip_name.clone();
                        match self.save_grip(project, side, &name, actions) {
                            Ok(path) => output.info(format!("Saved the grip as {path}.")),
                            Err(why) => output.warning(why),
                        }
                    }
                }
            });
        }
    }

    /// Limb locks, when the headset tracks the body.
    fn limbs_section(&mut self, ui: &mut egui::Ui, output: &mut Output) {
        let offered = self
            .source
            .as_ref()
            .and_then(Source::offer)
            .is_some_and(|offer| offer.body_tracking);
        if !offered {
            return;
        }
        ui.separator();
        ui.strong(format!("{} Limb lock", icons::PERSON));
        ui.weak(tr(
            "Holds a limb in its shape now, relative to your hips, while you record the rest.",
        ));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = theme::space::XS;
            for limb in Limb::ALL {
                let locked = self.limb_locks.is_locked(limb);
                let label = if locked {
                    format!("{} {}", icons::LOCK, limb.name())
                } else {
                    limb.name().to_owned()
                };
                if ui.selectable_label(locked, label).clicked()
                    && let Err(why) = self.toggle_limb(limb)
                {
                    output.warning(why);
                }
            }
        });
    }

    fn check(&self, part: usize, now: f64, offered: bool) -> Check {
        // Guessed since it was last seen.
        let guessed = (1..=2).contains(&part)
            && self.guessed[part - 1].is_some_and(|at| {
                now - at <= SEEN_FOR && self.seen[part].is_none_or(|seen| at >= seen)
            });
        if !offered {
            Check::NotOffered
        } else if guessed {
            Check::Guessed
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
                ui.weak(tr(
                    "Select a character (or its body) in the Explorer to record onto it.",
                ));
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
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Keys"));
            let before = self.parts;
            ui.checkbox(&mut self.parts.body, tr("Head, body and arms"))
                .on_hover_text(tr("The base layer: the head, spine and arms, the hands turning at the wrists."));
            ui.checkbox(&mut self.parts.fingers, tr("Fingers"))
                .on_hover_text(tr("The fingers layer. On its own (untick the body) it makes a fingers-only take, such as a grip or a trigger squeeze, to put on top of any body animation."));
            ui.checkbox(&mut self.parts.legs, tr("Legs"))
                .on_hover_text(tr("With body tracking: the thighs, shins and feet. A Quest estimates the legs from the rest of the body rather than seeing them, so untick this to animate the legs another way."));
            if !self.parts.body && !self.parts.fingers && !self.parts.legs {
                self.parts = before;
            }
            changed |= self.parts != before;
        });
        changed |= ui
            .checkbox(&mut self.mirror, tr("Mirror (left-handed to right-handed)"))
            .on_hover_text(
                tr("Flips the recording left to right before it goes onto the character: what your left hand did, its right hand does. The take file keeps your recording as made."),
            )
            .changed();
        let mut auto = self.eye_height.is_none();
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Eye height"));
            if ui
                .checkbox(&mut auto, tr("From the recording"))
                .on_hover_text(tr("Sizes you to the character by how high your eyes are when you stand. Untick to type it in."))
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
            ui.label(tr("Start"));
            ui.radio_value(&mut self.start, Start::Countdown, tr("After 3 s"));
            ui.radio_value(
                &mut self.start,
                Start::HandsUp,
                tr("When both hands are up"),
            );
        });
        let can_record = self.tracking() && self.solver().is_ok();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.tracking() && self.character.is_some(),
                    egui::Button::new(format!("{} Calibrate", icons::PERSON)),
                )
                .on_hover_text(tr(
                    "Stand straight and look ahead, then press: lines you up with the character",
                ))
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
                    if ui.button(tr("Cancel")).clicked() {
                        self.phase = Phase::Idle;
                    }
                }
            }
        });
        if !can_record && self.phase == Phase::Idle && self.source.is_none() {
            ui.weak(tr("Connect a headset to record."));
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
            gap_strips(ui, recorded, now);
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(140.0));
            });
            ui.checkbox(
                &mut self.also_other_hand,
                if self.mirror {
                    tr("Also save it as recorded")
                } else {
                    tr("Also save it mirrored")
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
            ui.weak(tr("Saved here (open one to trim or key it):"));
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

/// A strip a hand across the recorded take: where it was lost and blended
/// over, where its grip was locked, and the playhead.
fn gap_strips(ui: &mut egui::Ui, recorded: &Recorded, now: f64) {
    let palette = theme::palette(ui.ctx());
    let duration = f64::from(recorded.take.duration.max(1e-3));
    let playhead = (now - recorded.playing_since).rem_euclid(duration);
    for side in HandSide::BOTH {
        let gaps: Vec<&Gap> = recorded
            .settings
            .gaps
            .iter()
            .filter(|gap| gap.side == side)
            .collect();
        let locks: Vec<&GripLock> = recorded
            .settings
            .locks
            .iter()
            .filter(|lock| lock.side == side)
            .collect();
        let lost: f64 = gaps.iter().map(|gap| gap.seconds()).sum();
        let summary = match gaps.len() {
            0 => "seen throughout".to_owned(),
            1 => format!("lost once ({lost:.1} s), blended over"),
            n => format!("lost {n} times ({lost:.1} s), blended over"),
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Your {} hand", side.name().to_lowercase()));
            if gaps.is_empty() {
                ui.weak(summary);
            } else {
                ui.colored_label(palette.warning, summary);
            }
        });
        let width = ui.available_width().max(40.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 8.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, palette.inset);
        let x = |time: f64| rect.left() + rect.width() * (time / duration).clamp(0.0, 1.0) as f32;
        let span = |from: f64, to: f64, color, top: f32, bottom: f32| {
            let left = x(from);
            let right = x(to).max(left + 2.0);
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(left..=right, top..=bottom),
                1.0,
                color,
            );
        };
        for lock in &locks {
            span(
                lock.from,
                lock.to,
                palette.accent,
                rect.top(),
                rect.center().y,
            );
        }
        for gap in &gaps {
            span(
                gap.from,
                gap.to,
                palette.warning,
                rect.center().y,
                rect.bottom(),
            );
        }
        let at = x(playhead);
        painter.line_segment(
            [egui::pos2(at, rect.top()), egui::pos2(at, rect.bottom())],
            egui::Stroke::new(1.5, palette.text),
        );
    }
    if recorded.settings.locks.is_empty() && recorded.settings.gaps.is_empty() {
        return;
    }
    ui.weak(tr(
        "Top half: grip locked. Bottom half: hand lost and blended over.",
    ));
}

/// A recording's grip and limb locks.
type Locks = (Vec<GripLock>, Vec<LimbLock>);

fn locks_of(settings: &SolveSettings) -> Locks {
    (settings.locks.clone(), settings.limb_locks.clone())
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
    /// Reported, but out of the cameras' view: the runtime's guess.
    Guessed,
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
            Check::Guessed => (
                icons::WARNING_CIRCLE,
                palette.warning,
                "out of view (guessed)",
            ),
            Check::NotOffered => (icons::MINUS_CIRCLE, palette.text_muted, "not supported"),
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icon).color(color));
            ui.label(label);
            ui.weak(note);
        });
    }
}
