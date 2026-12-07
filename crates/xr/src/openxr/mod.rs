//! The OpenXR headset (phase XR2): a headset reached through the system's
//! OpenXR runtime, such as WiVRn or Monado on Linux.
//!
//! [`OpenXrHeadset::connect`] loads the OpenXR loader at run time, opens a
//! session and starts a thread that reads the headset about 90 times a
//! second: the head (OpenXR's view space, between the eyes), both hands'
//! 26 joints (`XR_EXT_hand_tracking`) and both controllers (grip and aim
//! poses, trigger, squeeze and buttons), all in the stage space (floor
//! level, Y up, metres). [`poll`](Headset::poll) hands over what it read.
//!
//! The session is headless (`XR_MND_headless`): it draws nothing, so it
//! needs no graphics device and no frame loop, and the headset shows its
//! own passthrough or home while recording. Monado-based runtimes give a
//! headless session focus (and so controller input) as soon as it begins. WiVRn and Monado offer it. Runtimes without it
//! (Meta Quest Link, SteamVR) need a session that draws, which arrives
//! with XR4 (`docs/research/xr/README.md`).
//!
//! The only module of the engine's XR crate allowed `unsafe`: loading the
//! loader and creating the session are `unsafe` in the `openxr` crate.

#![allow(unsafe_code)]

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ::openxr as oxr;
use glam::{Quat, Vec3};

use crate::frame::{Controller, HAND_JOINTS, Hand, HandSide, Pose, TrackedFrame, buttons};
use crate::headset::{Headset, HeadsetInfo, Tracks};

/// How often the thread reads the headset.
const TICK: Duration = Duration::from_micros(11_111);

/// The frames kept for a caller that stops polling (about 20 s); older
/// ones are dropped first.
const KEEP: usize = 1800;

/// How long [`OpenXrHeadset::connect`] waits for the runtime to answer.
const CONNECT_WAIT: Duration = Duration::from_secs(20);

/// Why the headset couldn't be reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnectError {
    /// No OpenXR loader on this machine (`libopenxr_loader.so.1`,
    /// `openxr_loader.dll`).
    NoLoader(String),
    /// The loader found no active runtime, or the runtime refused.
    NoRuntime(String),
    /// The runtime has no headset connected.
    NoHeadset(String),
    /// The runtime can't run a session that draws nothing.
    NoHeadless { runtime: String },
    /// Anything else the runtime refused.
    Failed(String),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLoader(why) => write!(
                f,
                "no OpenXR loader on this computer ({why}); install your headset's runtime (WiVRn, Monado, SteamVR or Meta Quest Link)"
            ),
            Self::NoRuntime(why) => write!(
                f,
                "no OpenXR runtime answered ({why}); start WiVRn (or your headset's runtime) first"
            ),
            Self::NoHeadset(why) => write!(
                f,
                "the OpenXR runtime has no headset ({why}); connect the headset to it first"
            ),
            Self::NoHeadless { runtime } => write!(
                f,
                "{runtime} can't track without drawing (no XR_MND_headless); recording through it arrives in XR4, use WiVRn or Monado for now"
            ),
            Self::Failed(why) => write!(f, "OpenXR failed: {why}"),
        }
    }
}

impl std::error::Error for ConnectError {}

/// What the runtime and headset offer, found while connecting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Offer {
    /// The runtime's name, such as `WiVRn`.
    pub runtime: String,
    pub runtime_version: String,
    /// The headset's name as the runtime gives it.
    pub system: String,
    /// Whether the headset tracks its place, not only its turn.
    pub position_tracking: bool,
    /// Hand tracking (`XR_EXT_hand_tracking`) is on offer and the headset
    /// supports it.
    pub hand_tracking: bool,
    /// Body tracking extensions on offer (`XR_FB_body_tracking`,
    /// `XR_META_body_tracking_full_body`); read from XR3 on.
    pub body_tracking: bool,
    pub full_body_tracking: bool,
    /// `XR_FB_passthrough` on offer.
    pub passthrough: bool,
    /// Hands and controllers tracked at once
    /// (`XR_META_simultaneous_hands_and_controllers`).
    pub hands_and_controllers: bool,
    /// Every extension the runtime offers, sorted.
    pub extensions: Vec<String>,
    /// Controller layouts the runtime refused, with why (not fatal).
    pub notes: Vec<String>,
}

/// Where the session is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Status {
    /// OpenXR's session state, such as `FOCUSED`.
    pub state: String,
    /// The session runs: frames are being read.
    pub running: bool,
    /// The runtime gives this session input (controllers and buttons).
    pub focused: bool,
    /// The controller layout in use for each hand, such as
    /// `/interaction_profiles/oculus/touch_controller`; empty when none.
    pub profiles: [String; 2],
    /// Why the thread stopped, if it did.
    pub error: Option<String>,
    /// Frames read so far.
    pub frames: u64,
}

#[derive(Default)]
struct Shared {
    frames: Vec<TrackedFrame>,
    status: Status,
}

/// A headset reached through OpenXR. Dropping it ends the session.
pub struct OpenXrHeadset {
    offer: Offer,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl OpenXrHeadset {
    /// Connects to the system's OpenXR runtime and starts reading the
    /// headset. Frames arrive once the runtime starts the session, which
    /// can wait until the headset is worn.
    pub fn connect() -> Result<Self, ConnectError> {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, answer) = mpsc::channel();
        let thread = {
            let shared = shared.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("axcenity-xr".to_owned())
                .spawn(move || run(&stop, &shared, ready))
                .map_err(|err| ConnectError::Failed(err.to_string()))?
        };
        let offer = match answer.recv_timeout(CONNECT_WAIT) {
            Ok(Ok(offer)) => offer,
            Ok(Err(err)) => {
                let _ = thread.join();
                return Err(err);
            }
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                return Err(ConnectError::NoRuntime(
                    "it didn't answer in 20 seconds".to_owned(),
                ));
            }
        };
        Ok(Self {
            offer,
            shared,
            stop,
            thread: Some(thread),
        })
    }

    /// What the runtime and headset offer.
    pub fn offer(&self) -> &Offer {
        &self.offer
    }

    /// Where the session is now.
    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }
}

impl Drop for OpenXrHeadset {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Headset for OpenXrHeadset {
    fn info(&self) -> HeadsetInfo {
        HeadsetInfo {
            runtime: self.offer.runtime.clone(),
            system: self.offer.system.clone(),
            tracks: Tracks {
                head: true,
                hands: self.offer.hand_tracking,
                fingers: self.offer.hand_tracking,
                body: false,
                controllers: true,
            },
        }
    }

    fn poll(&mut self) -> Vec<TrackedFrame> {
        std::mem::take(&mut lock(&self.shared).frames)
    }
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The session thread: opens everything, says so, then reads until told
/// to stop or the runtime ends the session.
fn run(
    stop: &AtomicBool,
    shared: &Mutex<Shared>,
    ready: mpsc::Sender<Result<Offer, ConnectError>>,
) {
    let mut link = match Link::open() {
        Ok(link) => link,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok(link.offer.clone()));
    let result = link.read_until(stop, shared);
    let mut shared = lock(shared);
    shared.status.running = false;
    shared.status.focused = false;
    if let Err(err) = result {
        shared.status.error = Some(err.to_string());
    }
}

/// One hand's (subaction path's) controller actions and spaces.
struct Side {
    path: oxr::Path,
    grip: oxr::Space,
    aim: oxr::Space,
}

/// Everything the thread holds open.
struct Link {
    offer: Offer,
    instance: oxr::Instance,
    session: oxr::Session<oxr::Headless>,
    actions: oxr::ActionSet,
    grip: oxr::Action<oxr::Posef>,
    trigger: oxr::Action<f32>,
    squeeze: oxr::Action<f32>,
    /// Button actions and the bit each sets.
    buttons: Vec<(oxr::Action<bool>, u32)>,
    sides: [Side; 2],
    stage: oxr::Space,
    view: oxr::Space,
    trackers: Option<[oxr::HandTracker; 2]>,
    running: bool,
    started: Instant,
}

fn failed(err: oxr::sys::Result) -> ConnectError {
    ConnectError::Failed(err.to_string())
}

impl Link {
    fn open() -> Result<Self, ConnectError> {
        // SAFETY: the system's OpenXR loader conforms to the specification
        // (it is the Khronos loader every runtime installs).
        let entry = unsafe { oxr::Entry::load(&()) }
            .map_err(|err| ConnectError::NoLoader(err.to_string()))?;
        let available = entry
            .enumerate_extensions()
            .map_err(|err| ConnectError::NoRuntime(err.to_string()))?;

        let mut wanted = oxr::ExtensionSet::default();
        wanted.mnd_headless = available.mnd_headless;
        wanted.ext_hand_tracking = available.ext_hand_tracking;
        #[cfg(windows)]
        {
            wanted.khr_win32_convert_performance_counter_time =
                available.khr_win32_convert_performance_counter_time;
        }
        #[cfg(not(windows))]
        {
            wanted.khr_convert_timespec_time = available.khr_convert_timespec_time;
        }
        let instance = entry
            .create_instance(
                &oxr::ApplicationInfo {
                    application_name: "Axcenity XR",
                    application_version: 1,
                    engine_name: "Axcenity",
                    engine_version: 1,
                    api_version: oxr::Version::new(1, 0, 0),
                },
                &wanted,
                &[],
                &(),
            )
            .map_err(|err| ConnectError::NoRuntime(err.to_string()))?;
        let properties = instance.properties().map_err(failed)?;
        let runtime = properties.runtime_name.clone();
        let system = instance
            .system(oxr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(|err| ConnectError::NoHeadset(err.to_string()))?;
        let system_properties = instance.system_properties(system).map_err(failed)?;

        let mut extensions: Vec<String> = available
            .names()
            .into_iter()
            .map(|name| {
                String::from_utf8_lossy(name)
                    .trim_end_matches('\0')
                    .to_owned()
            })
            .chain(available.other.iter().map(|name| {
                String::from_utf8_lossy(name)
                    .trim_end_matches('\0')
                    .to_owned()
            }))
            .collect();
        extensions.sort();
        extensions.dedup();
        let hand_tracking =
            available.ext_hand_tracking && instance.supports_hand_tracking(system).unwrap_or(false);
        let mut offer = Offer {
            runtime: runtime.clone(),
            runtime_version: properties.runtime_version.to_string(),
            system: system_properties.system_name.clone(),
            position_tracking: system_properties.tracking_properties.position_tracking,
            hand_tracking,
            body_tracking: available.fb_body_tracking,
            full_body_tracking: available.meta_body_tracking_full_body,
            passthrough: available.fb_passthrough,
            hands_and_controllers: available.meta_simultaneous_hands_and_controllers,
            extensions,
            notes: Vec::new(),
        };
        if !available.mnd_headless {
            return Err(ConnectError::NoHeadless { runtime });
        }
        #[cfg(windows)]
        let has_clock = available.khr_win32_convert_performance_counter_time;
        #[cfg(not(windows))]
        let has_clock = available.khr_convert_timespec_time;
        if !has_clock {
            return Err(ConnectError::Failed(format!(
                "{runtime} can't tell the time (no time conversion extension)"
            )));
        }

        // Controller actions, one set for both hands.
        let path = |name: &str| instance.string_to_path(name).map_err(failed);
        let hands = [path("/user/hand/left")?, path("/user/hand/right")?];
        let actions = instance
            .create_action_set("axcenity_mocap", "Axcenity motion capture", 0)
            .map_err(failed)?;
        let grip = actions
            .create_action::<oxr::Posef>("grip_pose", "Grip", &hands)
            .map_err(failed)?;
        let aim = actions
            .create_action::<oxr::Posef>("aim_pose", "Aim", &hands)
            .map_err(failed)?;
        let trigger = actions
            .create_action::<f32>("trigger", "Trigger", &hands)
            .map_err(failed)?;
        let squeeze = actions
            .create_action::<f32>("squeeze", "Squeeze", &hands)
            .map_err(failed)?;
        let mut button_actions = Vec::new();
        for (name, label, bit) in [
            ("primary", "Primary button", buttons::PRIMARY),
            ("secondary", "Secondary button", buttons::SECONDARY),
            ("thumbstick", "Thumbstick click", buttons::THUMBSTICK),
            ("menu", "Menu", buttons::MENU),
        ] {
            let action = actions
                .create_action::<bool>(name, label, &hands)
                .map_err(failed)?;
            button_actions.push((action, bit));
        }
        let [primary, secondary, thumbstick, menu] = [0, 1, 2, 3].map(|i| &button_actions[i].0);

        // What each controller layout calls the inputs. A runtime refusing
        // one layout keeps the others.
        let layouts = controller_layouts();
        for layout in &layouts {
            let mut binds = Vec::new();
            let mut bad = None;
            for (input, kind) in &layout.inputs {
                match instance.string_to_path(input) {
                    Ok(p) => binds.push(match kind {
                        Input::Grip => oxr::Binding::new(&grip, p),
                        Input::Aim => oxr::Binding::new(&aim, p),
                        Input::Trigger => oxr::Binding::new(&trigger, p),
                        Input::Squeeze => oxr::Binding::new(&squeeze, p),
                        Input::Primary => oxr::Binding::new(primary, p),
                        Input::Secondary => oxr::Binding::new(secondary, p),
                        Input::Thumbstick => oxr::Binding::new(thumbstick, p),
                        Input::Menu => oxr::Binding::new(menu, p),
                    }),
                    Err(err) => bad = Some(format!("{input}: {err}")),
                }
            }
            let result = match bad {
                Some(why) => Err(why),
                None => instance
                    .string_to_path(layout.profile)
                    .and_then(|profile| {
                        instance.suggest_interaction_profile_bindings(profile, &binds)
                    })
                    .map_err(|err| err.to_string()),
            };
            if let Err(why) = result {
                offer.notes.push(format!("{}: {why}", layout.profile));
            }
        }

        // SAFETY: a headless session takes no graphics handles, so there is
        // nothing for the caller to keep valid.
        let (session, _, _) = unsafe {
            instance.create_session::<oxr::Headless>(system, &oxr::headless::SessionCreateInfo {})
        }
        .map_err(failed)?;
        session.attach_action_sets(&[&actions]).map_err(failed)?;
        let stage = session
            .create_reference_space(oxr::ReferenceSpaceType::STAGE, oxr::Posef::IDENTITY)
            .or_else(|_| {
                session.create_reference_space(oxr::ReferenceSpaceType::LOCAL, oxr::Posef::IDENTITY)
            })
            .map_err(failed)?;
        let view = session
            .create_reference_space(oxr::ReferenceSpaceType::VIEW, oxr::Posef::IDENTITY)
            .map_err(failed)?;
        let side = |path: oxr::Path| -> Result<Side, ConnectError> {
            Ok(Side {
                path,
                grip: grip
                    .create_space(&session, path, oxr::Posef::IDENTITY)
                    .map_err(failed)?,
                aim: aim
                    .create_space(&session, path, oxr::Posef::IDENTITY)
                    .map_err(failed)?,
            })
        };
        let sides = [side(hands[0])?, side(hands[1])?];
        let trackers = if hand_tracking {
            let left = session.create_hand_tracker(oxr::Hand::LEFT);
            let right = session.create_hand_tracker(oxr::Hand::RIGHT);
            match (left, right) {
                (Ok(left), Ok(right)) => Some([left, right]),
                (Err(err), _) | (_, Err(err)) => {
                    offer.notes.push(format!("hand trackers: {err}"));
                    offer.hand_tracking = false;
                    None
                }
            }
        } else {
            None
        };
        drop(aim);

        Ok(Self {
            offer,
            instance,
            session,
            actions,
            grip,
            trigger,
            squeeze,
            buttons: button_actions,
            sides,
            stage,
            view,
            trackers,
            running: false,
            started: Instant::now(),
        })
    }

    /// Reads the headset every [`TICK`] until `stop` or the session ends.
    fn read_until(
        &mut self,
        stop: &AtomicBool,
        shared: &Mutex<Shared>,
    ) -> Result<(), ConnectError> {
        let mut events = oxr::EventDataBuffer::new();
        let mut next = Instant::now();
        while !stop.load(Ordering::Relaxed) {
            if !self.handle_events(&mut events, shared)? {
                break;
            }
            if self.running {
                let frame = self.read()?;
                let mut shared = lock(shared);
                shared.frames.push(frame);
                let over = shared.frames.len().saturating_sub(KEEP);
                shared.frames.drain(..over);
                shared.status.frames += 1;
            }
            next += TICK;
            let now = Instant::now();
            if next > now {
                std::thread::sleep(next - now);
            } else {
                next = now;
            }
        }
        if self.running {
            let _ = self.session.request_exit();
        }
        Ok(())
    }

    /// Answers the runtime's events. False once the session is over.
    fn handle_events(
        &mut self,
        events: &mut oxr::EventDataBuffer,
        shared: &Mutex<Shared>,
    ) -> Result<bool, ConnectError> {
        while let Some(event) = self.instance.poll_event(events).map_err(failed)? {
            match event {
                oxr::Event::SessionStateChanged(change) => {
                    let state = change.state();
                    match state {
                        oxr::SessionState::READY => {
                            self.session
                                .begin(oxr::ViewConfigurationType::PRIMARY_STEREO)
                                .map_err(failed)?;
                            self.running = true;
                            self.started = Instant::now();
                        }
                        oxr::SessionState::STOPPING => {
                            self.session.end().map_err(failed)?;
                            self.running = false;
                        }
                        oxr::SessionState::EXITING | oxr::SessionState::LOSS_PENDING => {
                            let mut shared = lock(shared);
                            shared.status.state = format!("{state:?}");
                            return Ok(false);
                        }
                        _ => {}
                    }
                    let mut shared = lock(shared);
                    shared.status.state = format!("{state:?}");
                    shared.status.running = self.running;
                    shared.status.focused = state == oxr::SessionState::FOCUSED;
                }
                oxr::Event::InteractionProfileChanged(_) => {
                    let profiles = self.sides.each_ref().map(|side| {
                        self.session
                            .current_interaction_profile(side.path)
                            .ok()
                            .filter(|path| *path != oxr::Path::NULL)
                            .and_then(|path| self.instance.path_to_string(path).ok())
                            .unwrap_or_default()
                    });
                    lock(shared).status.profiles = profiles;
                }
                oxr::Event::InstanceLossPending(_) => return Ok(false),
                _ => {}
            }
        }
        Ok(true)
    }

    /// One frame: the head, hands and controllers now.
    fn read(&self) -> Result<TrackedFrame, ConnectError> {
        // Not focused answers with a success code and inactive actions.
        self.session
            .sync_actions(&[oxr::ActiveActionSet::new(&self.actions)])
            .map_err(failed)?;
        let time = self.instance.now().map_err(failed)?;
        let mut frame = TrackedFrame {
            time: self.started.elapsed().as_secs_f64(),
            ..TrackedFrame::default()
        };
        frame.head = located(self.view.locate(&self.stage, time).ok());
        if let Some(trackers) = &self.trackers {
            for side in HandSide::BOTH {
                let joints = self
                    .stage
                    .locate_hand_joints(&trackers[side.index()], time)
                    .ok()
                    .flatten();
                frame.hands[side.index()] = joints.and_then(|joints| hand(&joints));
            }
        }
        for side in HandSide::BOTH {
            frame.controllers[side.index()] = self.controller(&self.sides[side.index()], time);
        }
        Ok(frame)
    }

    fn controller(&self, side: &Side, time: oxr::Time) -> Option<Controller> {
        if !self
            .grip
            .is_active(&self.session, side.path)
            .unwrap_or(false)
        {
            return None;
        }
        let grip = located(side.grip.locate(&self.stage, time).ok())?;
        let aim = located(side.aim.locate(&self.stage, time).ok()).unwrap_or(grip);
        let value = |action: &oxr::Action<f32>| {
            action
                .state(&self.session, side.path)
                .map_or(0.0, |state| state.current_state)
        };
        let buttons = self
            .buttons
            .iter()
            .filter(|(action, _)| {
                action
                    .state(&self.session, side.path)
                    .is_ok_and(|state| state.current_state)
            })
            .fold(0, |bits, (_, bit)| bits | bit);
        Some(Controller {
            grip,
            aim,
            trigger: value(&self.trigger),
            squeeze: value(&self.squeeze),
            buttons,
        })
    }
}

/// Both the place and the turn are known.
fn valid() -> oxr::SpaceLocationFlags {
    oxr::SpaceLocationFlags::POSITION_VALID | oxr::SpaceLocationFlags::ORIENTATION_VALID
}

fn pose(pose: &oxr::Posef) -> Pose {
    let o = pose.orientation;
    let p = pose.position;
    Pose {
        position: Vec3::new(p.x, p.y, p.z),
        orientation: Quat::from_xyzw(o.x, o.y, o.z, o.w).normalize(),
    }
}

/// The pose, when the runtime knows both its place and turn.
fn located(location: Option<oxr::SpaceLocation>) -> Option<Pose> {
    let location = location?;
    location
        .location_flags
        .contains(valid())
        .then(|| pose(&location.pose))
}

/// A hand, when every joint's place and turn are known.
fn hand(joints: &oxr::HandJointLocations) -> Option<Hand> {
    if joints
        .iter()
        .any(|joint| !joint.location_flags.contains(valid()))
    {
        return None;
    }
    let mut hand = Hand {
        joints: [Pose::IDENTITY; HAND_JOINTS],
    };
    for (i, joint) in joints.iter().enumerate().take(HAND_JOINTS) {
        hand.joints[i] = pose(&joint.pose);
    }
    Some(hand)
}

/// An input a controller layout binds.
#[derive(Clone, Copy)]
enum Input {
    Grip,
    Aim,
    Trigger,
    Squeeze,
    Primary,
    Secondary,
    Thumbstick,
    Menu,
}

struct Layout {
    profile: &'static str,
    inputs: Vec<(String, Input)>,
}

/// The controller layouts suggested to the runtime: Quest's Touch
/// controllers, Valve Index and the plain layout every runtime has.
fn controller_layouts() -> Vec<Layout> {
    let both = |input: &str, kind: Input| {
        ["left", "right"].map(|hand| (format!("/user/hand/{hand}/input/{input}"), kind))
    };
    let one =
        |hand: &str, input: &str, kind: Input| (format!("/user/hand/{hand}/input/{input}"), kind);
    let poses = || {
        let mut inputs = both("grip/pose", Input::Grip).to_vec();
        inputs.extend(both("aim/pose", Input::Aim));
        inputs
    };
    let mut touch = poses();
    touch.extend(both("trigger/value", Input::Trigger));
    touch.extend(both("squeeze/value", Input::Squeeze));
    touch.extend(both("thumbstick/click", Input::Thumbstick));
    touch.extend([
        one("left", "x/click", Input::Primary),
        one("left", "y/click", Input::Secondary),
        one("left", "menu/click", Input::Menu),
        one("right", "a/click", Input::Primary),
        one("right", "b/click", Input::Secondary),
    ]);
    let mut index = poses();
    index.extend(both("trigger/value", Input::Trigger));
    index.extend(both("squeeze/value", Input::Squeeze));
    index.extend(both("thumbstick/click", Input::Thumbstick));
    index.extend(both("a/click", Input::Primary));
    index.extend(both("b/click", Input::Secondary));
    let mut simple = poses();
    simple.extend(both("select/click", Input::Trigger));
    simple.extend(both("menu/click", Input::Menu));
    vec![
        Layout {
            profile: "/interaction_profiles/oculus/touch_controller",
            inputs: touch,
        },
        Layout {
            profile: "/interaction_profiles/valve/index_controller",
            inputs: index,
        },
        Layout {
            profile: "/interaction_profiles/khr/simple_controller",
            inputs: simple,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_binds_both_poses_and_the_trigger() {
        for layout in controller_layouts() {
            for hand in ["left", "right"] {
                for input in ["grip/pose", "aim/pose"] {
                    let path = format!("/user/hand/{hand}/input/{input}");
                    assert!(
                        layout.inputs.iter().any(|(p, _)| *p == path),
                        "{} lacks {path}",
                        layout.profile
                    );
                }
                assert!(layout.inputs.iter().any(|(p, kind)| {
                    p.starts_with(&format!("/user/hand/{hand}/")) && matches!(kind, Input::Trigger)
                }));
            }
        }
    }

    #[test]
    fn a_hand_needs_every_joint() {
        let joint = oxr::HandJointLocation {
            location_flags: valid(),
            pose: oxr::Posef::IDENTITY,
            radius: 0.01,
        };
        let mut joints = [joint; HAND_JOINTS];
        assert!(hand(&joints).is_some());
        joints[7].location_flags = oxr::SpaceLocationFlags::ORIENTATION_VALID;
        assert!(hand(&joints).is_none());
    }
}
