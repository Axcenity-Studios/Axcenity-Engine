//! The Mocap view's face camera (face capture, stage C3): a webcam (or a
//! phone used as one) films the performer, Google's face models follow
//! their face (`axcenity-facecap`), and the character copies it live: its
//! face controls, eyes and head. A short walk-through of faces calibrates
//! the solver to the performer first. Recordings are saved as a
//! `.facetake` (what the tracker saw in each picture, never the pictures,
//! so it can be solved again) and a clip keying the character's
//! FaceControls and head, which plays like any other clip.
//!
//! An iPhone's depth camera can be the source instead (stage C4): Epic's
//! Live Link Face app sends what ARKit measures over the local network
//! (`axcenity_facecap::live_link`), and the performer's still face stands
//! in for the calibration.
//!
//! The camera and the tracker run on a thread of their own; pictures stay
//! on this computer and are shown only here. The design:
//! `docs/research/face-capture.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread::JoinHandle;
use std::time::Duration;

use axcenity_anim::files::{ClipFile, Interp, PropertyKeyframe, PropertyName, PropertyTrack};
use axcenity_anim::{HeadTurn, HumanoidMap, bone_numbers, bone_paths};
use axcenity_assets::{Assets, BoneTransform, Model, Rig};
use axcenity_camera::{CameraInfo, Request};
use axcenity_core::face::{CapturePart, FACE_CONTROLS, face_control};
use axcenity_facecap::calibrate::CalibrationStep;
use axcenity_facecap::live_link::{self, DepthFace, LiveLinkFrame};
use axcenity_facecap::{
    Calibration, Calibrator, Face, FaceRecorded, FaceTake, Picture, Prompt, Solved, Solver,
    SolverOptions, TakeFrame, Tracker, TrackerOptions, models,
};
use axcenity_locale::tr;
use axcenity_render::glam::Quat;
use eframe::egui;

use super::super::store;
use super::super::{Output, StudioAction, remember};
use crate::theme::{self, icons};

/// Seconds the performer holds still for their phone's neutral face.
const HOLD_STILL: f64 = 1.5;

/// The camera picture is shown this wide (pixels), at most.
const PREVIEW_WIDTH: u32 = 480;
/// Seconds of countdown before recording starts.
const COUNTDOWN: f64 = 3.0;
/// The neck's share of the head's turn.
const NECK_SHARE: f32 = 0.4;
/// A clip's control keys are dropped where the keys around them come
/// within this of them, and a bone's within this many radians.
const KEEP_IF_OFF_BY: f32 = 0.01;
const KEEP_IF_TURNED_BY: f32 = 0.004;
/// A face smaller than this between the eyes' outer corners (pixels) is
/// read less well: the performer is asked to come closer.
const SMALL_FACE: f32 = 70.0;
/// What a take's face tracks are keyed on: the FaceControls of this name
/// inside the character's body.
pub(in crate::animation) const FACE_TARGET: &str = "FaceControls";

/// The editor's folder for the face models and the performer's
/// calibration (`None` in tests, which must not touch it).
fn data_folder() -> Option<PathBuf> {
    #[cfg(test)]
    {
        None
    }
    #[cfg(not(test))]
    {
        eframe::storage_dir(crate::APP_ID).map(|data| data.join(models::FOLDER_NAME))
    }
}

/// Which parts of the face the character copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::animation) struct Parts {
    pub eyes: bool,
    pub gaze: bool,
    pub brows: bool,
    pub mouth: bool,
    pub head: bool,
}

impl Default for Parts {
    fn default() -> Parts {
        Parts {
            eyes: true,
            gaze: true,
            brows: true,
            mouth: true,
            head: true,
        }
    }
}

impl Parts {
    /// Whether control `name` is copied.
    fn keeps(&self, name: &str) -> bool {
        // The parts a playing take then holds of the face (`CapturePart`).
        match face_control(name).and_then(CapturePart::of_control) {
            Some(CapturePart::Eyes) => self.eyes,
            Some(CapturePart::Gaze) => self.gaze,
            Some(CapturePart::Brows) => self.brows,
            Some(CapturePart::Mouth) => self.mouth,
            Some(CapturePart::Head) | None => false,
        }
    }
}

/// Where the face models are.
enum Models {
    Missing,
    Downloading(Receiver<Result<(), String>>),
    Ready(PathBuf),
    Failed(String),
}

/// One picture from the camera thread.
struct Seen {
    /// Seconds since the camera started.
    time: f64,
    face: Option<Face>,
    /// The picture, made smaller for showing.
    picture: egui::ColorImage,
    /// The camera picture's own size.
    size: [u32; 2],
}

/// One frame from the phone, and when it came (seconds since listening).
struct Heard {
    time: f64,
    frame: LiveLinkFrame,
}

enum Message {
    Started(String),
    Seen(Box<Seen>),
    Heard(Box<Heard>),
    Failed(String),
}

/// Where the face comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::animation) enum Source {
    /// A webcam (or a phone used as one), tracked here.
    Webcam,
    /// An iPhone's depth camera through Live Link Face.
    Phone,
}

/// The camera (or phone) thread: films, tracks and sends what it saw.
struct Capture {
    /// The camera's or phone's name, for the take.
    name: String,
    stop: Arc<AtomicBool>,
    messages: Receiver<Message>,
    thread: Option<JoinHandle<()>>,
    /// How the camera sends pictures, once it started.
    describe: Option<String>,
}

impl Capture {
    fn start(camera: CameraInfo, models: PathBuf) -> Capture {
        let name = camera.name.clone();
        Capture::on_thread(name, "face camera", move |stop, send| {
            film(&camera, &models, stop, send)
        })
    }

    /// Listens for Live Link Face on `port`.
    fn listen(port: u16) -> Capture {
        Capture::on_thread(tr("iPhone").to_owned(), "face phone", move |stop, send| {
            listen(port, stop, send)
        })
    }

    fn on_thread(
        name: String,
        thread: &str,
        work: impl FnOnce(&AtomicBool, &mpsc::Sender<Message>) + Send + 'static,
    ) -> Capture {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, messages) = mpsc::channel();
        let thread = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name(thread.into())
                .spawn(move || work(&stop, &send))
                .ok()
        };
        Capture {
            name,
            stop,
            messages,
            thread,
            describe: None,
        }
    }
}

/// The phone thread's work until `stop`.
fn listen(port: u16, stop: &AtomicBool, send: &mpsc::Sender<Message>) {
    let mut receiver = match live_link::Receiver::open(port) {
        Ok(receiver) => receiver,
        Err(why) => {
            let _ = send.send(Message::Failed(format!(
                "Can't listen for the phone on port {port}: {why}."
            )));
            return;
        }
    };
    let _ = send.send(Message::Started(format!(
        "Listening on port {}",
        receiver.port()
    )));
    let started = std::time::Instant::now();
    while !stop.load(Ordering::Relaxed) {
        match receiver.next(Duration::from_millis(250)) {
            Ok(Some(frame)) => {
                let heard = Heard {
                    time: started.elapsed().as_secs_f64(),
                    frame,
                };
                if send.send(Message::Heard(Box::new(heard))).is_err() {
                    return;
                }
            }
            Ok(None) => {}
            Err(why) => {
                let _ = send.send(Message::Failed(why.to_string()));
                return;
            }
        }
    }
}

/// This computer's address on the local network, for the phone to send
/// to: the one a connection out would use (nothing is sent).
fn local_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.0.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip()).filter(|ip| !ip.is_unspecified())
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// The camera thread's work until `stop`.
fn film(camera: &CameraInfo, models: &Path, stop: &AtomicBool, send: &mpsc::Sender<Message>) {
    let mut tracker = match Tracker::open(models, TrackerOptions::default()) {
        Ok(tracker) => tracker,
        Err(why) => {
            let _ = send.send(Message::Failed(format!(
                "The face models won't load: {why}."
            )));
            return;
        }
    };
    let mut open = match axcenity_camera::Camera::open(&camera.id, Request::default()) {
        Ok(open) => open,
        Err(why) => {
            let _ = send.send(Message::Failed(format!("{}: {why}.", camera.name)));
            return;
        }
    };
    let _ = send.send(Message::Started(open.describe()));
    while !stop.load(Ordering::Relaxed) {
        match open.next(Duration::from_millis(250)) {
            Ok(Some(frame)) => {
                let face = Picture::new(frame.width, frame.height, &frame.rgb)
                    .and_then(|picture| tracker.track(&picture).ok().flatten());
                let seen = Seen {
                    time: frame.time,
                    face,
                    picture: smaller(frame.width, frame.height, &frame.rgb),
                    size: [frame.width, frame.height],
                };
                if send.send(Message::Seen(Box::new(seen))).is_err() {
                    return;
                }
            }
            Ok(None) => {}
            Err(why) => {
                let _ = send.send(Message::Failed(why.to_string()));
                return;
            }
        }
    }
}

/// An RGB picture at most [`PREVIEW_WIDTH`] wide, for showing.
fn smaller(width: u32, height: u32, rgb: &[u8]) -> egui::ColorImage {
    let step = width.div_ceil(PREVIEW_WIDTH).max(1) as usize;
    let (w, h) = (width as usize, height as usize);
    let (out_w, out_h) = (w / step, h / step);
    let mut pixels = Vec::with_capacity(out_w * out_h * 3);
    for y in 0..out_h {
        for x in 0..out_w {
            let at = ((y * step) * w + x * step) * 3;
            pixels.extend_from_slice(rgb.get(at..at + 3).unwrap_or(&[0, 0, 0]));
        }
    }
    egui::ColorImage::from_rgb([out_w, out_h], &pixels)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::animation) enum Phase {
    Idle,
    Counting {
        at: f64,
    },
    /// Recording since the first picture's time (camera seconds).
    Recording {
        since: Option<f64>,
    },
}

/// The character's head, for turning it.
struct Head {
    mesh: String,
    turn: Option<HeadTurn>,
    bone: Option<usize>,
}

/// The face camera's state.
pub(in crate::animation) struct FaceMocap {
    cameras: Option<Vec<CameraInfo>>,
    pub camera: Option<String>,
    capture: Option<Capture>,
    models: Models,
    seen: Option<Seen>,
    texture: Option<egui::TextureHandle>,
    /// Pictures tracked a second, smoothed.
    rate: f32,
    calibrator: Option<Calibrator>,
    solver: Option<Solver>,
    pub options: SolverOptions,
    pub parts: Parts,
    solved: Option<Solved>,
    pub phase: Phase,
    frames: Vec<TakeFrame>,
    /// A take just recorded, playing since (egui seconds).
    pub recorded: Option<(FaceTake, f64)>,
    pub name: String,
    head: Option<Head>,
    /// The preview was framed on the face.
    framed: bool,
    /// Clips saved here, newest last.
    pub saved: Vec<String>,
    problem: Option<String>,
    pub source: Source,
    /// The phone's newest frame.
    heard: Option<Heard>,
    /// The performer's still face from the phone, once taken.
    phone_neutral: Option<DepthFace>,
    /// Taking it: since when, and the faces so far.
    holding_still: Option<(Option<f64>, Vec<DepthFace>)>,
    /// The phone's faces recorded, with their times from the start.
    phone_frames: Vec<(f64, Option<DepthFace>)>,
}

impl Default for FaceMocap {
    fn default() -> FaceMocap {
        FaceMocap {
            cameras: None,
            camera: None,
            capture: None,
            models: Models::Missing,
            seen: None,
            texture: None,
            rate: 0.0,
            calibrator: None,
            solver: None,
            options: SolverOptions::default(),
            parts: Parts::default(),
            solved: None,
            phase: Phase::Idle,
            frames: Vec::new(),
            recorded: None,
            name: "Face take".to_owned(),
            head: None,
            framed: false,
            saved: Vec::new(),
            problem: None,
            source: Source::Webcam,
            heard: None,
            phone_neutral: None,
            holding_still: None,
            phone_frames: Vec::new(),
        }
    }
}

impl FaceMocap {
    /// Looks for cameras, the face models and a saved calibration (the
    /// first time the face camera is shown).
    pub fn open(&mut self) {
        if self.cameras.is_none() {
            self.refresh_cameras();
        }
        if let Models::Missing = self.models
            && let Some(folder) = data_folder()
            && models::installed(&folder)
        {
            self.models = Models::Ready(folder);
        }
        if self.solver.is_none()
            && let Some(calibration) = load_calibration()
        {
            self.solver = Some(Solver::new(calibration, self.options));
        }
        if self.phone_neutral.is_none() {
            self.phone_neutral = load_phone_neutral();
        }
        self.framed = false;
    }

    fn refresh_cameras(&mut self) {
        let cameras = axcenity_camera::cameras();
        if self
            .camera
            .as_ref()
            .is_none_or(|id| cameras.iter().all(|c| &c.id != id))
        {
            self.camera = cameras.first().map(|c| c.id.clone());
        }
        self.cameras = Some(cameras);
    }

    /// Whether the camera runs.
    pub fn filming(&self) -> bool {
        self.capture.is_some()
    }

    /// Starts the chosen camera, or listening for the phone.
    pub fn start(&mut self) -> Result<(), String> {
        if self.source == Source::Phone {
            self.problem = None;
            self.heard = None;
            self.rate = 0.0;
            self.capture = Some(Capture::listen(live_link::PORT));
            return Ok(());
        }
        let Models::Ready(folder) = &self.models else {
            return Err(tr("Download the face models first.").to_owned());
        };
        let camera = self
            .cameras
            .iter()
            .flatten()
            .find(|c| Some(&c.id) == self.camera.as_ref())
            .cloned()
            .ok_or(tr("Choose a camera first."))?;
        self.problem = None;
        self.seen = None;
        self.rate = 0.0;
        self.capture = Some(Capture::start(camera, folder.clone()));
        Ok(())
    }

    /// Stops the camera (and a recording or calibration under way).
    pub fn stop(&mut self) {
        self.capture = None;
        self.calibrator = None;
        if matches!(self.phase, Phase::Recording { .. }) {
            self.finish_recording(0.0);
        }
        self.phase = Phase::Idle;
        self.seen = None;
        self.heard = None;
        self.holding_still = None;
    }

    /// Takes in what the camera thread and the model download sent.
    pub fn update(&mut self, now: f64) {
        if let Models::Downloading(done) = &self.models {
            match done.try_recv() {
                Ok(Ok(())) => {
                    self.models = data_folder()
                        .map_or(Models::Failed("no data folder".into()), Models::Ready);
                }
                Ok(Err(why)) => self.models = Models::Failed(why),
                Err(TryRecvError::Disconnected) => {
                    self.models = Models::Failed(tr("the download stopped").to_owned())
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        let mut messages = Vec::new();
        if let Some(capture) = &mut self.capture {
            loop {
                match capture.messages.try_recv() {
                    Ok(message) => messages.push(message),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        messages.push(Message::Failed(tr("The camera stopped.").to_owned()));
                        break;
                    }
                }
            }
        }
        for message in messages {
            match message {
                Message::Started(describe) => {
                    if let Some(capture) = &mut self.capture {
                        capture.describe = Some(describe);
                    }
                }
                Message::Failed(why) => {
                    self.problem = Some(why);
                    self.stop();
                }
                Message::Seen(seen) => self.take_in(*seen, now),
                Message::Heard(heard) => self.hear(*heard),
            }
        }
        if let Phase::Counting { at } = self.phase
            && now >= at
        {
            self.frames.clear();
            self.phase_frames_clear();
            self.phase = Phase::Recording { since: None };
        }
    }

    /// One picture's face: calibrates, solves and records it.
    fn take_in(&mut self, seen: Seen, now: f64) {
        let dt = self
            .seen
            .as_ref()
            .map_or(1.0 / 30.0, |last| (seen.time - last.time).max(1e-3) as f32);
        self.rate += (1.0 / dt - self.rate) * 0.1;
        let face = seen.face.as_ref();
        if let Some(calibrator) = &mut self.calibrator
            && calibrator.take(face, dt) == CalibrationStep::Finished
        {
            if let Some(calibration) = calibrator.calibration() {
                save_calibration(&calibration);
                self.solver = Some(Solver::new(calibration, self.options));
            }
            self.calibrator = None;
        }
        if let Some(solver) = &mut self.solver {
            self.solved = Some(solver.solve(face, dt));
        }
        if let Phase::Recording { since } = &mut self.phase {
            let start = *since.get_or_insert(seen.time);
            self.frames.push(TakeFrame {
                time: seen.time - start,
                face: seen.face.clone(),
            });
        }
        let _ = now;
        self.seen = Some(seen);
    }

    fn phase_frames_clear(&mut self) {
        self.phone_frames.clear();
    }

    /// One frame from the phone: its still face, solved and recorded.
    fn hear(&mut self, heard: Heard) {
        let dt = self
            .heard
            .as_ref()
            .map_or(1.0 / 60.0, |last| (heard.time - last.time).max(1e-3) as f32);
        self.rate += (1.0 / dt - self.rate) * 0.1;
        let face = heard.frame.face;
        if let Some((since, faces)) = &mut self.holding_still {
            faces.push(face);
            if heard.time - *since.get_or_insert(heard.time) >= HOLD_STILL {
                let neutral = mean_face(faces);
                save_phone_neutral(&neutral);
                self.phone_neutral = Some(neutral);
                self.holding_still = None;
            }
        }
        if let Some(neutral) = &self.phone_neutral {
            self.solved = Some(live_link::solve(
                &face,
                Some(neutral),
                self.options.look_limits,
                self.options.mirror,
            ));
        }
        if let Phase::Recording { since } = &mut self.phase {
            let start = *since.get_or_insert(heard.time);
            self.phone_frames.push((heard.time - start, Some(face)));
        }
        self.heard = Some(heard);
    }

    /// Takes the performer's still face from the phone (over
    /// [`HOLD_STILL`] seconds).
    pub fn hold_still(&mut self) {
        self.holding_still = Some((None, Vec::new()));
    }

    /// Starts the calibration walk-through: every face, or the neutral
    /// face only (`quick`).
    pub fn calibrate(&mut self, quick: bool) {
        self.calibrator = Some(if quick {
            Calibrator::with(Vec::new())
        } else {
            Calibrator::new()
        });
    }

    /// Starts recording after the countdown.
    pub fn record(&mut self, now: f64) -> Result<(), String> {
        if self.source == Source::Phone && self.phone_neutral.is_none() {
            return Err(tr(
                "Take your neutral face first: the character copies your face from your resting face.",
            )
            .to_owned());
        }
        if self.source == Source::Webcam && self.solver.is_none() {
            return Err(tr(
                "Calibrate first: the character copies your face from your neutral face.",
            )
            .to_owned());
        }
        if !self.filming() {
            return Err(tr("Start the camera first.").to_owned());
        }
        self.recorded = None;
        self.phase = Phase::Counting {
            at: now + COUNTDOWN,
        };
        Ok(())
    }

    /// Stops recording: the take is solved and plays on the character.
    pub fn finish_recording(&mut self, now: f64) {
        self.phase = Phase::Idle;
        if self.source == Source::Phone {
            let faces = std::mem::take(&mut self.phone_frames);
            if let (Some(neutral), true) = (self.phone_neutral, faces.len() >= 2) {
                let recorded = FaceRecorded {
                    camera: self.heard.as_ref().map_or_else(
                        || tr("iPhone").to_owned(),
                        |h| format!("Live Link Face: {}", h.frame.subject),
                    ),
                    ..Default::default()
                };
                let take = FaceTake::solve_depth(
                    &self.name,
                    recorded,
                    faces,
                    neutral,
                    self.options.look_limits,
                    self.options.mirror,
                );
                self.recorded = Some((take, now));
            }
            return;
        }
        let frames = std::mem::take(&mut self.frames);
        let Some(solver) = &self.solver else {
            return;
        };
        if frames.len() < 2 {
            return;
        }
        let recorded = FaceRecorded {
            camera: self
                .capture
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_default(),
            width: self.seen.as_ref().map_or(0, |s| s.size[0]),
            height: self.seen.as_ref().map_or(0, |s| s.size[1]),
        };
        let take = FaceTake::solve(
            &self.name,
            recorded,
            frames,
            solver.calibration().clone(),
            self.options,
        );
        self.recorded = Some((take, now));
    }

    /// Solves the recorded take again (after Mirror changed).
    pub fn resolve(&mut self) {
        if let Some((take, since)) = self.recorded.take() {
            self.recorded = Some((take.solved_again(self.options), since));
        }
        if let Some(solver) = &self.solver {
            self.solver = Some(Solver::new(solver.calibration().clone(), self.options));
        }
    }

    /// The face to show: the recorded take playing, else the live face.
    /// Each standard control's value, and the head's turn.
    pub fn face_now(&self, now: f64) -> Option<(Vec<f32>, Quat)> {
        let (named, head): (Vec<(&str, f32)>, Quat) = match &self.recorded {
            Some((take, since)) => {
                let duration = take.duration().max(1e-3);
                let frame = take.at((now - since).rem_euclid(duration))?;
                (
                    take.controls
                        .iter()
                        .map(String::as_str)
                        .zip(frame.controls.iter().copied())
                        .collect(),
                    frame.head,
                )
            }
            None => {
                let solved = self.solved.as_ref()?;
                (solved.controls.clone(), solved.head)
            }
        };
        let mut controls = vec![0.0; FACE_CONTROLS.len()];
        for (name, value) in named {
            if self.parts.keeps(name)
                && let Some(i) = face_control(name)
            {
                controls[i] = value;
            }
        }
        let head = if self.parts.head {
            head
        } else {
            Quat::IDENTITY
        };
        Some((controls, head))
    }

    /// The character at rest with its head turned as the face is, and the
    /// face's controls, for the preview.
    pub fn shown(
        &mut self,
        mesh: &str,
        model: &Model,
        assets: &Assets,
        now: f64,
    ) -> Option<(Vec<BoneTransform>, Vec<f32>)> {
        let rig = model.rig.as_deref()?;
        if self.head.as_ref().is_none_or(|h| h.mesh != mesh) {
            let (map, _) = HumanoidMap::for_skeleton(&rig.bones, &assets.rig_definitions());
            self.head = Some(Head {
                mesh: mesh.to_owned(),
                turn: HeadTurn::bind(rig, &map),
                bone: map.get(axcenity_anim::HumanBone::Head),
            });
            self.framed = false;
        }
        let mut pose = rig.rest_pose();
        let (controls, head) = self
            .face_now(now)
            .unwrap_or((vec![0.0; FACE_CONTROLS.len()], Quat::IDENTITY));
        if let Some(turn) = self.head.as_ref().and_then(|h| h.turn.as_ref()) {
            turn.turn(&mut pose, head, NECK_SHARE);
        }
        Some((pose, controls))
    }

    /// Frames the preview on the face, once a character is shown.
    pub fn frame(&mut self, preview: &mut super::super::object_preview::ObjectPreview) {
        if !self.framed
            && let Some(bone) = self.head.as_ref().and_then(|h| h.bone)
        {
            self.framed = preview.frame_bone(bone);
        }
    }

    /// Saves the recorded take as a `.facetake` and a clip of it keying
    /// the character's FaceControls (and head, with Head on), as one undo
    /// step. Returns the clip's path.
    pub fn save(
        &mut self,
        project: &Path,
        rig: Option<&Rig>,
        actions: &mut Vec<StudioAction>,
    ) -> Result<String, String> {
        let (take, _) = self
            .recorded
            .as_mut()
            .ok_or(tr("Nothing is recorded yet."))?;
        let name = store::check_name(&self.name)?;
        let head = self.head.as_ref().and_then(|h| h.turn.as_ref());
        let clip = face_clip(take, self.parts, rig.zip(head));
        let (_, written) = store::save_face_take(project, &name, take, &clip)
            .map_err(|err| format!("Could not save the take: {err}"))?;
        let path = written.path.clone();
        remember(actions, format!("Record {name}"), written.files, None);
        self.saved.push(path.clone());
        self.recorded = None;
        Ok(path)
    }

    /// Listens for the phone on `port` (tests: not the usual one).
    #[cfg(test)]
    pub fn listen_on(&mut self, port: u16) {
        self.source = Source::Phone;
        self.capture = Some(Capture::listen(port));
    }

    /// The phone's still face, once taken (tests).
    #[cfg(test)]
    pub fn phone_neutral(&self) -> Option<DepthFace> {
        self.phone_neutral
    }

    /// Calibrates to `calibration` without the walk-through (tests).
    #[cfg(test)]
    pub fn use_calibration(&mut self, calibration: Calibration) {
        self.solver = Some(Solver::new(calibration, self.options));
    }

    /// Starts downloading the face models.
    fn download(&mut self) {
        let Some(folder) = data_folder() else {
            self.models = Models::Failed(tr("this editor has no data folder").to_owned());
            return;
        };
        let (send, done) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(
                models::install(&folder)
                    .map(|_| ())
                    .map_err(|e| e.to_string()),
            );
        });
        self.models = Models::Downloading(done);
    }
}

/// The mean of `faces` (at least one).
fn mean_face(faces: &[DepthFace]) -> DepthFace {
    let mut sum = [0.0f32; DepthFace::NUMBERS];
    for face in faces {
        for (s, v) in sum.iter_mut().zip(face.numbers()) {
            *s += v;
        }
    }
    let n = faces.len().max(1) as f32;
    DepthFace::from_numbers(&sum.map(|s| s / n)).expect("all its numbers")
}

/// The performer's still face from the phone, saved.
fn load_phone_neutral() -> Option<DepthFace> {
    let path = data_folder()?.join("phone-neutral.json");
    let numbers: Vec<f32> = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    DepthFace::from_numbers(&numbers)
}

fn save_phone_neutral(face: &DepthFace) {
    if let Some(folder) = data_folder()
        && let Ok(json) = serde_json::to_vec(&face.numbers().to_vec())
        && std::fs::create_dir_all(&folder).is_ok()
    {
        let _ = std::fs::write(folder.join("phone-neutral.json"), json);
    }
}

/// The performer's saved calibration.
fn load_calibration() -> Option<Calibration> {
    let path = data_folder()?.join("calibration.json");
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn save_calibration(calibration: &Calibration) {
    if let Some(folder) = data_folder()
        && let Ok(json) = serde_json::to_vec_pretty(calibration)
        && std::fs::create_dir_all(&folder).is_ok()
    {
        let _ = std::fs::write(folder.join("calibration.json"), json);
    }
}

/// A clip of `take`: a track for each control `parts` keeps that moves,
/// on the body's [`FACE_TARGET`], and with a rig and its head, the neck's
/// and head's turns. Keys the keys around them already make are left out.
pub(in crate::animation) fn face_clip(
    take: &FaceTake,
    parts: Parts,
    head: Option<(&Rig, &HeadTurn)>,
) -> ClipFile {
    let start = take.frames.first().map_or(0.0, |f| f.time);
    let times: Vec<f64> = take.frames.iter().map(|f| f.time - start).collect();
    let mut clip = ClipFile::new(take.duration());
    for (c, name) in take.controls.iter().enumerate() {
        let Some(property) = PropertyName::face(name).filter(|_| parts.keeps(name)) else {
            continue;
        };
        let keys: Vec<(f64, Vec<f32>)> = times
            .iter()
            .zip(&take.solved)
            .map(|(&t, s)| (t, vec![s.controls.get(c).copied().unwrap_or(0.0)]))
            .collect();
        if keys.iter().all(|(_, v)| v[0].abs() < KEEP_IF_OFF_BY) {
            continue;
        }
        let same = |a: &[f32], b: &[f32]| (a[0] - b[0]).abs() <= KEEP_IF_OFF_BY;
        clip.tracks.push(track(
            format!("face{}", clip.tracks.len() + 1),
            FACE_TARGET,
            property,
            simplify(keys, same),
        ));
    }
    if let Some((rig, turn)) = head.filter(|_| parts.head) {
        let rest = rig.rest_pose();
        let poses: Vec<Vec<BoneTransform>> = take
            .solved
            .iter()
            .map(|s| {
                let mut pose = rest.clone();
                turn.turn(&mut pose, s.head, NECK_SHARE);
                pose
            })
            .collect();
        let paths = bone_paths(rig);
        for (bone, path) in paths.iter().enumerate() {
            let moved = poses
                .iter()
                .any(|p| p[bone].rotation.dot(rest[bone].rotation).abs() < 1.0 - 1e-7);
            if !moved {
                continue;
            }
            let mut last: Option<Quat> = None;
            let keys = times
                .iter()
                .zip(&poses)
                .map(|(&t, pose)| {
                    let mut transform = pose[bone];
                    // Each turn on the same side as the last, so keys blend
                    // the short way.
                    if last.is_some_and(|last| last.dot(transform.rotation) < 0.0) {
                        transform.rotation = -transform.rotation;
                    }
                    last = Some(transform.rotation);
                    (t, bone_numbers(&transform))
                })
                .collect();
            let same = |a: &[f32], b: &[f32]| {
                let (qa, qb) = (Quat::from_slice(&a[3..7]), Quat::from_slice(&b[3..7]));
                qa.normalize().angle_between(qb.normalize()) <= KEEP_IF_TURNED_BY
            };
            clip.tracks.push(track(
                format!("head{}", clip.tracks.len() + 1),
                path,
                PropertyName::Bone,
                simplify(keys, same),
            ));
        }
    }
    clip
}

fn track(
    id: String,
    target: &str,
    property: PropertyName,
    keys: Vec<(f64, Vec<f32>)>,
) -> PropertyTrack {
    PropertyTrack {
        id,
        target: target.to_owned(),
        property,
        keys: keys
            .into_iter()
            .enumerate()
            .map(|(i, (time, value))| PropertyKeyframe {
                id: format!("k{}", i + 1),
                time,
                value,
                interp: Interp::Linear,
                easing: None,
                bezier: None,
            })
            .collect(),
    }
}

/// `keys` without those that a straight line between the keys kept
/// around them comes `same` to (as do all those dropped between).
fn simplify(
    keys: Vec<(f64, Vec<f32>)>,
    same: impl Fn(&[f32], &[f32]) -> bool,
) -> Vec<(f64, Vec<f32>)> {
    if keys.len() <= 2 {
        return keys;
    }
    let lerp = |a: &[f32], b: &[f32], t: f32| -> Vec<f32> {
        a.iter().zip(b).map(|(a, b)| a + (b - a) * t).collect()
    };
    let mut kept = vec![0];
    for next in 2..keys.len() {
        let from = *kept.last().expect("the first is kept");
        let (a, b) = (&keys[from], &keys[next]);
        let span = (b.0 - a.0).max(1e-12);
        let fits = (from + 1..next).all(|between| {
            let (time, value) = &keys[between];
            same(&lerp(&a.1, &b.1, ((time - a.0) / span) as f32), value)
        });
        if !fits {
            kept.push(next - 1);
        }
    }
    kept.push(keys.len() - 1);
    kept.into_iter().map(|i| keys[i].clone()).collect()
}

/// What a calibration prompt asks, for the overlay.
fn prompt_text(prompt: Prompt) -> &'static str {
    prompt.instruction()
}

// The panel and the overlay.
impl FaceMocap {
    /// The panel: camera, calibration and recording. Returns a clip to
    /// open, when one of those saved here is clicked.
    #[allow(clippy::too_many_arguments)]
    pub fn panel(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        rig: Option<&Rig>,
        has_character: bool,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) -> Option<String> {
        self.camera_section(ui, output);
        ui.separator();
        self.calibrate_section(ui);
        ui.separator();
        self.record_section(ui, project, rig, has_character, now, output, actions)
    }

    fn camera_section(&mut self, ui: &mut egui::Ui, output: &mut Output) {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Face camera", icons::WEBCAM));
        // Said plainly until a real webcam, a phone and an iPhone have been
        // tried (face capture C5).
        ui.colored_label(
            palette.warning,
            format!(
                "{} {}",
                icons::WARNING,
                tr("Not tried with real cameras yet: face capture has only been checked on recorded videos and test data so far, so expect rough edges.")
            ),
        );
        ui.add_enabled_ui(!self.filming(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.source, Source::Webcam, tr("Webcam"))
                    .on_hover_text(tr("Any webcam, or a phone used as one."));
                ui.selectable_value(&mut self.source, Source::Phone, tr("iPhone depth camera"))
                    .on_hover_text(tr("An iPhone with Face ID, through Epic's free Live Link Face app: reads the face in depth, so it's steadier and sees the tongue."));
            });
        });
        if self.source == Source::Phone {
            self.phone_section(ui, output);
            return;
        }
        ui.label(tr("Film your face with a webcam (or a phone used as one) and the character copies it: its face, eyes and head."));
        match &self.models {
            Models::Ready(_) => {}
            Models::Missing | Models::Failed(_) => {
                if let Models::Failed(why) = &self.models {
                    ui.colored_label(
                        palette.error,
                        format!(
                            "{} The face models didn't download: {why}",
                            icons::WARNING_CIRCLE
                        ),
                    );
                }
                ui.weak(tr("Face capture uses Google's free face models (Apache-2.0, 3.8 MB). They download once from Google and run on this computer; your camera picture never leaves it."));
                if ui
                    .button(format!("{} Download face models", icons::DOWNLOAD_SIMPLE))
                    .clicked()
                {
                    self.download();
                }
                return;
            }
            Models::Downloading(_) => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Downloading the face models…"));
                });
                ui.ctx().request_repaint_after(Duration::from_millis(200));
                return;
            }
        }
        let cameras = self.cameras.clone().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            let chosen = cameras
                .iter()
                .find(|c| Some(&c.id) == self.camera.as_ref())
                .map_or(tr("No camera found"), |c| c.name.as_str());
            ui.add_enabled_ui(!self.filming(), |ui| {
                egui::ComboBox::from_id_salt("face camera choice")
                    .selected_text(chosen)
                    .show_ui(ui, |ui| {
                        for camera in &cameras {
                            ui.selectable_value(
                                &mut self.camera,
                                Some(camera.id.clone()),
                                &camera.name,
                            );
                        }
                    });
            });
            if !self.filming()
                && ui
                    .button(icons::ARROWS_CLOCKWISE)
                    .on_hover_text(tr("Look for cameras again"))
                    .clicked()
            {
                self.refresh_cameras();
            }
        });
        if cameras.is_empty() {
            ui.weak(tr("Plug in a webcam, or use your phone as one (Android: plug it in by USB and pick Webcam; iPhone: Continuity Camera on a Mac), then look again."));
        }
        if let Some(problem) = &self.problem {
            ui.colored_label(
                palette.error,
                format!("{} {problem}", icons::WARNING_CIRCLE),
            );
        }
        if self.filming() {
            let describe = self.capture.as_ref().and_then(|c| c.describe.clone());
            match describe {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Starting the camera…"));
                    });
                }
                Some(describe) => {
                    ui.weak(format!("{describe} · tracking {:.0} a second", self.rate));
                    let face = self.seen.as_ref().and_then(|s| s.face.as_ref());
                    match face {
                        None => {
                            ui.colored_label(
                                palette.warning,
                                tr("No face in the picture: face the camera."),
                            );
                        }
                        Some(face) if face.eye_span() < SMALL_FACE => {
                            ui.colored_label(palette.warning, tr("Your face is small in the picture: come closer for a better read."));
                        }
                        Some(_) => {
                            ui.colored_label(
                                palette.success,
                                format!("{} Face found", icons::CHECK_CIRCLE),
                            );
                        }
                    }
                }
            }
            if ui.button(format!("{} Stop camera", icons::STOP)).clicked() {
                self.stop();
            }
        } else if ui
            .add_enabled(
                self.camera.is_some(),
                egui::Button::new(format!("{} Start camera", icons::WEBCAM)),
            )
            .clicked()
            && let Err(why) = self.start()
        {
            output.warning(why);
        }
        ui.weak(tr(
            "Light your face from the front, and keep the camera at eye height.",
        ));
    }

    /// The phone as the source: how to send to this computer, and whether
    /// it does.
    fn phone_section(&mut self, ui: &mut egui::Ui, output: &mut Output) {
        let palette = theme::palette(ui.ctx());
        ui.label(tr("In Live Link Face on your iPhone, choose Live Link (ARKit). In its settings, under Live Link, add a target with this computer's address and port 11111. The phone and this computer must be on the same network."));
        let address =
            local_address().map_or_else(|| tr("not on a network").to_owned(), |ip| ip.to_string());
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("This computer:"));
            ui.strong(format!("{address}   port {}", live_link::PORT));
        });
        if let Some(problem) = &self.problem {
            ui.colored_label(
                palette.error,
                format!("{} {problem}", icons::WARNING_CIRCLE),
            );
        }
        if self.filming() {
            match &self.heard {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Listening: nothing from the phone yet."));
                    });
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
                Some(heard) => {
                    ui.colored_label(
                        palette.success,
                        format!(
                            "{} {} · {:.0} a second",
                            icons::CHECK_CIRCLE,
                            heard.frame.subject,
                            self.rate
                        ),
                    );
                }
            }
            if ui
                .button(format!("{} Stop listening", icons::STOP))
                .clicked()
            {
                self.stop();
            }
        } else if ui
            .button(format!("{} Start listening", icons::WIFI_HIGH))
            .clicked()
            && let Err(why) = self.start()
        {
            output.warning(why);
        }
        ui.weak(tr("Live Link Face is Epic's app, under its own terms. Only the face's numbers come over the network, never video."));
    }

    fn calibrate_section(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Calibrate", icons::SCAN_SMILEY));
        if self.source == Source::Phone {
            if self.holding_still.is_some() {
                ui.label(
                    egui::RichText::new(tr("Hold still and look ahead with a relaxed face"))
                        .strong(),
                );
                ui.spinner();
                return;
            }
            if self.phone_neutral.is_some() {
                ui.colored_label(
                    palette.success,
                    format!("{} Your resting face is set", icons::CHECK_CIRCLE),
                );
            } else {
                ui.label(tr("The depth camera needs only your resting face: hold still for a moment, looking ahead."));
            }
            if ui
                .add_enabled(
                    self.heard.is_some(),
                    egui::Button::new(format!("{} Neutral face", icons::SCAN_SMILEY)),
                )
                .on_disabled_hover_text(tr("Start listening, and send from the phone first."))
                .clicked()
            {
                self.hold_still();
            }
            return;
        }
        if let Some(calibrator) = &mut self.calibrator {
            if let CalibrationStep::Hold { prompt, progress } = calibrator.step() {
                ui.label(egui::RichText::new(prompt_text(prompt)).strong());
                ui.add(egui::ProgressBar::new(progress));
            }
            let mut cancel = false;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(format!("{} Again", icons::ARROW_COUNTER_CLOCKWISE))
                    .on_hover_text(tr("Make this face again"))
                    .clicked()
                {
                    calibrator.redo();
                }
                cancel = ui.button(tr("Cancel")).clicked();
            });
            if cancel {
                self.calibrator = None;
            }
            return;
        }
        match &self.solver {
            None => {
                ui.label(tr("Calibrate once: a minute of faces to make (shown over the preview) teaches the character how your face moves."));
            }
            Some(solver) => {
                let weak = solver.weak_prompts();
                if weak.is_empty() {
                    ui.colored_label(
                        palette.success,
                        format!("{} Calibrated to your face", icons::CHECK_CIRCLE),
                    );
                } else {
                    ui.colored_label(palette.warning, tr("Calibrated, but some faces moved too little to learn (typical faces stand in for them). Calibrate again making them bigger."));
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            let filming = self.filming();
            if ui
                .add_enabled(filming, egui::Button::new(format!("{} Calibrate", icons::SCAN_SMILEY)))
                .on_disabled_hover_text(tr("Start the camera first."))
                .on_hover_text(tr("About a minute: each face for a couple of seconds, then turn your head slowly around."))
                .clicked()
            {
                self.calibrate(false);
            }
            if ui
                .add_enabled(filming, egui::Button::new(tr("Neutral face only")))
                .on_disabled_hover_text(tr("Start the camera first."))
                .on_hover_text(tr("A few seconds: only your resting face. Quicker, but the character reads your moves less well."))
                .clicked()
            {
                self.calibrate(true);
            }
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn record_section(
        &mut self,
        ui: &mut egui::Ui,
        project: &Path,
        rig: Option<&Rig>,
        has_character: bool,
        now: f64,
        output: &mut Output,
        actions: &mut Vec<StudioAction>,
    ) -> Option<String> {
        let palette = theme::palette(ui.ctx());
        ui.strong(format!("{} Record", icons::RECORD));
        if !has_character {
            ui.weak(tr(
                "Select a character (or its body) in the Explorer to see it copy your face.",
            ));
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Copy from you"));
            ui.checkbox(&mut self.parts.eyes, tr("Eyes"));
            ui.checkbox(&mut self.parts.gaze, tr("Gaze"));
            ui.checkbox(&mut self.parts.brows, tr("Brows"));
            ui.checkbox(&mut self.parts.mouth, tr("Mouth"));
            ui.checkbox(&mut self.parts.head, tr("Head"));
        });
        if ui
            .checkbox(&mut self.options.mirror, tr("Mirror"))
            .on_hover_text(tr("The character copies you as a mirror would: when you raise your right brow, it raises its left."))
            .changed()
        {
            self.resolve();
        }
        ui.horizontal_wrapped(|ui| match self.phase {
            Phase::Idle => {
                let calibrated = match self.source {
                    Source::Webcam => self.solver.is_some(),
                    Source::Phone => self.phone_neutral.is_some(),
                };
                let can = self.filming()
                    && calibrated
                    && self.calibrator.is_none()
                    && self.holding_still.is_none();
                if ui
                    .add_enabled(
                        can,
                        egui::Button::new(
                            egui::RichText::new(format!("{} Record", icons::RECORD))
                                .color(palette.error),
                        ),
                    )
                    .clicked()
                    && let Err(why) = self.record(now)
                {
                    output.warning(why);
                }
            }
            Phase::Counting { .. } => {
                if ui.button(tr("Cancel")).clicked() {
                    self.phase = Phase::Idle;
                }
            }
            Phase::Recording { .. } => {
                if ui.button(format!("{} Stop", icons::STOP)).clicked() {
                    self.finish_recording(now);
                }
            }
        });
        let mut open = None;
        if let Some((take, _)) = &self.recorded {
            ui.add_space(theme::space::S);
            ui.label(format!(
                "Recorded {:.1} s. It plays on the character until you save it.",
                take.duration()
            ));
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Name"));
                ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(140.0));
            });
            let mut save = false;
            let mut discard = false;
            ui.horizontal_wrapped(|ui| {
                save = ui.button(format!("{} Save", icons::FLOPPY_DISK)).clicked();
                discard = ui.button(format!("{} Discard", icons::TRASH)).clicked();
            });
            if save {
                match self.save(project, rig, actions) {
                    Ok(clip) => output.info(format!("Saved the face take as {clip}. It keys the FaceControls named FaceControls inside the character's body.")),
                    Err(why) => output.error(why),
                }
            }
            if discard {
                self.recorded = None;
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

    /// Over the preview: the calibration prompt or the recording light at
    /// the top, and the camera picture with the face's points in a corner.
    pub fn overlay(&mut self, ui: &egui::Ui, rect: egui::Rect, now: f64) {
        let palette = theme::palette(ui.ctx());
        let big = egui::FontId::proportional(theme::type_scale::TITLE * 1.5);
        let top = rect.center_top() + egui::vec2(0.0, theme::space::L * 2.0);
        let calibrating = self.calibrator.as_ref().map(Calibrator::step);
        let still = self.holding_still.is_some();
        let headline = match (calibrating, self.phase) {
            _ if still => Some((
                tr("Hold still and look ahead with a relaxed face").to_owned(),
                palette.text,
            )),
            (Some(CalibrationStep::Hold { prompt, progress }), _) => Some((
                format!("{} {:.0} %", prompt_text(prompt), progress * 100.0),
                palette.text,
            )),
            (_, Phase::Counting { at }) => {
                Some((format!("{:.0}", (at - now).ceil().max(1.0)), palette.text))
            }
            (_, Phase::Recording { .. }) => {
                let seconds = match self.source {
                    Source::Phone => self.phone_frames.last().map_or(0.0, |f| f.0),
                    Source::Webcam => self.frames.last().map_or(0.0, |f| f.time),
                };
                Some((
                    format!("{} REC {seconds:.1} s", icons::RECORD),
                    palette.error,
                ))
            }
            _ if self.recorded.is_some() => Some((
                format!("{} Playing the recording", icons::PLAY),
                palette.text,
            )),
            _ => None,
        };
        if let Some((text, color)) = headline {
            ui.painter()
                .text(top, egui::Align2::CENTER_TOP, text, big, color);
        }
        let Some(seen) = &self.seen else {
            return;
        };
        let texture = match &mut self.texture {
            Some(texture) => {
                texture.set(seen.picture.clone(), egui::TextureOptions::LINEAR);
                texture.clone()
            }
            None => {
                let texture = ui.ctx().load_texture(
                    "face camera",
                    seen.picture.clone(),
                    egui::TextureOptions::LINEAR,
                );
                self.texture = Some(texture.clone());
                texture
            }
        };
        let [w, h] = seen.size.map(|v| v.max(1) as f32);
        let width = (rect.width() * 0.3).clamp(120.0, 360.0);
        let size = egui::vec2(width, width * h / w);
        let inset = egui::Rect::from_min_size(
            rect.right_bottom() - size - egui::vec2(theme::space::M, theme::space::M),
            size,
        );
        // Shown as a mirror, as people expect to see themselves.
        let flipped = egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0));
        ui.painter()
            .image(texture.id(), inset, flipped, egui::Color32::WHITE);
        ui.painter().rect_stroke(
            inset,
            2.0,
            egui::Stroke::new(1.0, palette.border),
            egui::StrokeKind::Outside,
        );
        if let Some(face) = &seen.face {
            let dot = palette.accent;
            for point in &face.points {
                let at = inset.min + egui::vec2((1.0 - point.x / w) * size.x, point.y / h * size.y);
                if inset.contains(at) {
                    ui.painter().circle_filled(at, 0.8, dot);
                }
            }
        }
    }
}
