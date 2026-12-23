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
//! With [`Options::display`] (the default) the session draws: a small
//! Vulkan device of its own ([`gpu`]) shows the status panel and wrist menu
//! the caller hands to [`OpenXrHeadset::show`] as quad layers ([`display`])
//! over the room when the runtime blends layers over passthrough, else over
//! black, and frames are read once a displayed frame. Without it, or when
//! the runtime can't make a Vulkan session, the session is headless
//! (`XR_MND_headless`): it draws nothing, needs no frame loop, and the
//! headset shows its own home while recording. Monado-based runtimes give
//! a headless session focus (and so controller input) as soon as it
//! begins; WiVRn and Monado offer it. Runtimes without it (Meta Quest Link,
//! SteamVR) need the drawing session.
//!
//! The only module of the engine's XR crate allowed `unsafe`: loading the
//! loader and creating the session are `unsafe` in the `openxr` crate.

#![allow(unsafe_code)]

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ::openxr as oxr;
use glam::{Quat, Vec3};

use crate::frame::{
    BODY_JOINTS, Body, BodyJoint, Controller, HAND_JOINTS, Hand, HandSide, Pose, TrackedFrame,
    buttons,
};
use crate::headset::{Headset, HeadsetInfo, Tracks};

mod display;
mod gpu;
mod play;
mod play_input;

pub use display::Shown;
pub use play::{PlayEye, PlayFrame, PlayHeadset, PlaySession, PlayStep, adopt_installed_runtime};
pub use play_input::{Holding, PlayController};

/// How often the thread reads the headset.
const TICK: Duration = Duration::from_micros(11_111);

/// The frames kept for a caller that stops polling (about 20 s); older
/// ones are dropped first.
const KEEP: usize = 1800;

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
    /// `XR_META_body_tracking_full_body` for the legs). Read when a body
    /// tracker could be made.
    pub body_tracking: bool,
    pub full_body_tracking: bool,
    /// `XR_FB_passthrough` on offer.
    pub passthrough: bool,
    /// Hands and controllers tracked at once
    /// (`XR_META_simultaneous_hands_and_controllers`).
    pub hands_and_controllers: bool,
    /// How the runtime can blend layers over the room
    /// (`ALPHA_BLEND` is passthrough on a Quest), best first.
    pub blend_modes: Vec<String>,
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
    /// Connected to the runtime ([`OpenXrHeadset::offer`] answers).
    pub connected: bool,
    /// Why connecting failed or the session ended early, if it did.
    pub failed: Option<ConnectError>,
    /// Frames read so far.
    pub frames: u64,
    /// What the headset shows.
    pub display: Showing,
    /// Why the panel can't show, if it can't.
    pub display_note: Option<String>,
}

/// What the headset shows while connected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Showing {
    /// Nothing of ours: a headless session (the headset's own home).
    #[default]
    Nothing,
    /// The panel and menu over the room (passthrough).
    OverRoom,
    /// The panel and menu over black.
    OverBlack,
}

/// How to connect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// Show the status panel and wrist menu in the headset (a session that
    /// draws). Off, or when it can't be made, the session is headless.
    pub display: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { display: true }
    }
}

#[derive(Default)]
struct Shared {
    offer: Option<Offer>,
    frames: Vec<TrackedFrame>,
    status: Status,
    shown: Shown,
}

/// A headset reached through OpenXR. Dropping it ends the session.
pub struct OpenXrHeadset {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl OpenXrHeadset {
    /// Starts connecting to the system's OpenXR runtime on a thread of its
    /// own and returns at once: the runtime can take as long as the
    /// headset does to join (WiVRn waits for its headset). [`offer`]
    /// answers once connected, [`status`] says how far it got or why it
    /// failed, and frames arrive once the runtime starts the session.
    ///
    /// [`offer`]: Self::offer
    /// [`status`]: Self::status
    pub fn connect() -> Self {
        Self::connect_with(Options::default())
    }

    /// [`connect`](Self::connect) with `options`.
    pub fn connect_with(options: Options) -> Self {
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let shared = shared.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("axcenity-xr".to_owned())
                .spawn(move || run(&stop, &shared, options))
        };
        let thread = match thread {
            Ok(thread) => Some(thread),
            Err(err) => {
                lock(&shared).status.failed = Some(ConnectError::Failed(err.to_string()));
                None
            }
        };
        Self {
            shared,
            stop,
            thread,
        }
    }

    /// What the runtime and headset offer, once connected.
    pub fn offer(&self) -> Option<Offer> {
        lock(&self.shared).offer.clone()
    }

    /// Where the session is now.
    pub fn status(&self) -> Status {
        lock(&self.shared).status.clone()
    }

    /// Shows `shown` in the headset from the next frame (when the session
    /// draws: [`Status::display`]).
    pub fn show(&self, shown: Shown) {
        lock(&self.shared).shown = shown;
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
        let offer = self.offer().unwrap_or_default();
        HeadsetInfo {
            runtime: offer.runtime,
            system: offer.system,
            tracks: Tracks {
                head: true,
                hands: offer.hand_tracking,
                fingers: offer.hand_tracking,
                body: offer.body_tracking,
                controllers: true,
            },
        }
    }

    fn poll(&mut self) -> Vec<TrackedFrame> {
        std::mem::take(&mut lock(&self.shared).frames)
    }
}

/// Hands `frame` over, dropping the oldest past [`KEEP`].
fn keep_frame(shared: &Mutex<Shared>, frame: TrackedFrame) {
    let mut shared = lock(shared);
    shared.frames.push(frame);
    let over = shared.frames.len().saturating_sub(KEEP);
    shared.frames.drain(..over);
    shared.status.frames += 1;
}

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The session thread: opens everything, says so, then reads until told
/// to stop or the runtime ends the session.
fn run(stop: &AtomicBool, shared: &Mutex<Shared>, options: Options) {
    let mut link = match Link::open(options) {
        Ok(link) => link,
        Err(err) => {
            lock(shared).status.failed = Some(err);
            return;
        }
    };
    {
        let mut shared = lock(shared);
        shared.offer = Some(link.offer.clone());
        shared.status.connected = true;
        shared.status.display = link.showing;
        shared.status.display_note = link.display_note.clone();
    }
    let result = link.read_until(stop, shared);
    let mut shared = lock(shared);
    shared.status.running = false;
    shared.status.focused = false;
    if let Err(err) = result {
        shared.status.failed = Some(err);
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
    /// First, so it's dropped (destroyed) while the session still lives:
    /// fields drop in the order they're declared.
    body: Option<BodyTracker>,
    /// The panel's swapchains and the frame loop, when the session draws.
    display: Option<display::Display>,
    showing: Showing,
    display_note: Option<String>,
    offer: Offer,
    instance: oxr::Instance,
    session: oxr::Session<oxr::AnyGraphics>,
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
    /// Each hand's controller layout in use (empty when none).
    profiles: [String; 2],
    running: bool,
    started: Instant,
    /// The newest frame read, for placing the panel.
    latest: Option<TrackedFrame>,
    /// Last, so it's destroyed after the session and everything made from
    /// it: the runtime uses the device until then.
    gpu: Option<gpu::Gpu>,
}

/// A drawing session's parts, before they join the [`Link`].
struct Drawing {
    gpu: gpu::Gpu,
    session: oxr::Session<oxr::Vulkan>,
    waiter: oxr::FrameWaiter,
    stream: oxr::FrameStream<oxr::Vulkan>,
}

/// Makes a drawing session on a Vulkan device of its own.
fn drawing(instance: &oxr::Instance, system: oxr::SystemId) -> Result<Drawing, String> {
    let gpu = gpu::Gpu::create(instance, system)?;
    // SAFETY: the handles come from `gpu`, made by the runtime for this
    // system, and `Link` keeps `gpu` until after the session is gone.
    let (session, waiter, stream) =
        unsafe { instance.create_session::<oxr::Vulkan>(system, &gpu.session_info()) }
            .map_err(|err| format!("Vulkan session: {err}"))?;
    Ok(Drawing {
        gpu,
        session,
        waiter,
        stream,
    })
}

/// The best way to blend layers over what's behind: over the room
/// (passthrough) if the runtime can, else over black.
fn blend_mode(modes: &[oxr::EnvironmentBlendMode]) -> (oxr::EnvironmentBlendMode, Showing) {
    if modes.contains(&oxr::EnvironmentBlendMode::ALPHA_BLEND) {
        (oxr::EnvironmentBlendMode::ALPHA_BLEND, Showing::OverRoom)
    } else if modes.contains(&oxr::EnvironmentBlendMode::ADDITIVE) {
        (oxr::EnvironmentBlendMode::ADDITIVE, Showing::OverRoom)
    } else {
        (oxr::EnvironmentBlendMode::OPAQUE, Showing::OverBlack)
    }
}

fn failed(err: oxr::sys::Result) -> ConnectError {
    ConnectError::Failed(err.to_string())
}

impl Link {
    fn open(options: Options) -> Result<Self, ConnectError> {
        // SAFETY: the system's OpenXR loader conforms to the specification
        // (it is the Khronos loader every runtime installs).
        let entry = unsafe { oxr::Entry::load(&()) }
            .map_err(|err| ConnectError::NoLoader(err.to_string()))?;
        let no_runtime =
            |err: oxr::sys::Result| ConnectError::NoRuntime(format!("{err}{}", runtime_hint()));
        let available = entry.enumerate_extensions().map_err(no_runtime)?;

        let mut wanted = oxr::ExtensionSet::default();
        wanted.mnd_headless = available.mnd_headless;
        wanted.khr_vulkan_enable2 = options.display && available.khr_vulkan_enable2;
        wanted.ext_hand_tracking = available.ext_hand_tracking;
        wanted.fb_body_tracking = available.fb_body_tracking;
        wanted.meta_body_tracking_full_body =
            available.fb_body_tracking && available.meta_body_tracking_full_body;
        wanted.meta_touch_controller_plus = available.meta_touch_controller_plus;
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
            .map_err(no_runtime)?;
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
            blend_modes: Vec::new(),
            hands_and_controllers: available.meta_simultaneous_hands_and_controllers,
            extensions,
            notes: Vec::new(),
        };
        let blend_modes = instance
            .enumerate_environment_blend_modes(system, oxr::ViewConfigurationType::PRIMARY_STEREO)
            .unwrap_or_default();
        offer.blend_modes = blend_modes.iter().map(|mode| format!("{mode:?}")).collect();
        if !available.mnd_headless && !wanted.khr_vulkan_enable2 {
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
        for layout in layouts
            .iter()
            .filter(|layout| !layout.touch_plus || available.meta_touch_controller_plus)
        {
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

        let mut display_note = None;
        let drawn = if wanted.khr_vulkan_enable2 {
            match drawing(&instance, system) {
                Ok(drawing) => Some(drawing),
                Err(why) => {
                    display_note = Some(why);
                    None
                }
            }
        } else {
            if options.display {
                display_note = Some(format!("{runtime} can't make a Vulkan session"));
            }
            None
        };
        let (session, gpu, frame_ends) = match drawn {
            Some(Drawing {
                gpu,
                session,
                waiter,
                stream,
            }) => (
                session.clone().into_any_graphics(),
                Some(gpu),
                Some((session, waiter, stream)),
            ),
            None => {
                if !available.mnd_headless {
                    return Err(ConnectError::NoHeadless { runtime });
                }
                // SAFETY: a headless session takes no graphics handles, so
                // there is nothing for the caller to keep valid.
                let (session, _, _) = unsafe {
                    instance.create_session::<oxr::Headless>(
                        system,
                        &oxr::headless::SessionCreateInfo {},
                    )
                }
                .map_err(failed)?;
                (session.into_any_graphics(), None, None)
            }
        };
        let (blend, mut showing) = blend_mode(&blend_modes);
        let display = match frame_ends {
            Some((drawing, waiter, stream)) => {
                match display::Display::new(&drawing, waiter, stream, blend) {
                    Ok(display) => Some(display),
                    Err(why) => {
                        // The session draws but can't show the panel: it
                        // still needs its frames ended.
                        display_note = Some(why);
                        showing = Showing::Nothing;
                        None
                    }
                }
            }
            None => {
                showing = Showing::Nothing;
                None
            }
        };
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
        let body = match instance.exts().fb_body_tracking {
            Some(fns) => {
                let full = offer.full_body_tracking;
                match BodyTracker::create(&session, fns, full) {
                    Ok(tracker) => Some(tracker),
                    Err(err) => {
                        offer.notes.push(format!("body tracker: {err}"));
                        offer.body_tracking = false;
                        offer.full_body_tracking = false;
                        None
                    }
                }
            }
            None => None,
        };

        Ok(Self {
            display,
            showing,
            display_note,
            gpu,
            latest: None,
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
            body,
            profiles: Default::default(),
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
            if self.running && self.display.is_some() {
                // The runtime paces a drawing session: a frame a display.
                self.draw_frame(shared)?;
                next = Instant::now();
                continue;
            }
            if self.running {
                let frame = self.read()?;
                keep_frame(shared, frame);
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

    /// One displayed frame: waits for the runtime, reads the headset and
    /// shows the panel and menu.
    fn draw_frame(&mut self, shared: &Mutex<Shared>) -> Result<(), ConnectError> {
        let Some(display) = &mut self.display else {
            return Ok(());
        };
        let frame = display.begin().map_err(failed)?;
        let tracked = self.read();
        if let Ok(tracked) = &tracked {
            self.latest = Some(tracked.clone());
            keep_frame(shared, tracked.clone());
        }
        let shown = lock(shared).shown.clone();
        let (Some(display), Some(gpu)) = (&mut self.display, &mut self.gpu) else {
            return Ok(());
        };
        let problem = display
            .end(frame, gpu, &self.stage, self.latest.as_ref(), &shown)
            .map_err(failed)?;
        if problem.is_some() {
            lock(shared).status.display_note = problem;
        }
        tracked.map(|_| ())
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
                    self.profiles = profiles.clone();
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
        if let Some(body) = &self.body {
            frame.body = body.locate(&self.stage, time);
        }
        for side in HandSide::BOTH {
            let i = side.index();
            let stand_in = self.trackers.is_some() && self.profiles[i] == SIMPLE_PROFILE;
            if !stand_in {
                frame.controllers[i] = self.controller(&self.sides[i], time);
            }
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

/// Where an OpenXR runtime says it lives, if it is installed in a known
/// place: WiVRn (Flatpak or package), Monado and SteamVR on Linux.
pub fn installed_runtimes() -> Vec<std::path::PathBuf> {
    use std::path::PathBuf;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut places: Vec<PathBuf> = vec![
        "/var/lib/flatpak/app/io.github.wivrn.wivrn/current/active/files/share/openxr/1/openxr_wivrn.json".into(),
        "/usr/share/openxr/1/openxr_wivrn.json".into(),
        "/usr/share/openxr/1/openxr_monado.json".into(),
    ];
    if let Some(home) = home {
        places.push(home.join(
            ".local/share/flatpak/app/io.github.wivrn.wivrn/current/active/files/share/openxr/1/openxr_wivrn.json",
        ));
        places.push(home.join(".steam/steam/steamapps/common/SteamVR/steamxr_linux64.json"));
    }
    if cfg!(target_os = "linux") {
        places.retain(|place| place.is_file());
    } else {
        places.clear();
    }
    places
}

/// Whether the OpenXR loader has a runtime to load on Linux: one named by
/// `XR_RUNTIME_JSON` or an `openxr/1/active_runtime.json` in the user's or
/// the system's config folders. Always true elsewhere (Windows keeps it
/// in the registry).
pub fn has_active_runtime() -> bool {
    if !cfg!(target_os = "linux") || std::env::var_os("XR_RUNTIME_JSON").is_some() {
        return true;
    }
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::Path::new(&home).join(".config"))
        });
    let config_dirs = std::env::var("XDG_CONFIG_DIRS").unwrap_or_else(|_| "/etc/xdg".to_owned());
    config_home
        .into_iter()
        .chain(config_dirs.split(':').map(std::path::PathBuf::from))
        .chain(["/etc".into()])
        .any(|dir| dir.join("openxr/1/active_runtime.json").is_file())
}

/// What to do when no runtime answers: which installed runtime to make
/// active, if no runtime is active and one is installed.
fn runtime_hint() -> String {
    if has_active_runtime() {
        return String::new();
    }
    match installed_runtimes().first() {
        Some(found) => format!(
            "; no OpenXR runtime is set as active, but one is installed at {0}: make it active in its own settings (WiVRn's dashboard) or with `mkdir -p ~/.config/openxr/1 && ln -sf '{0}' ~/.config/openxr/1/active_runtime.json`, or run with XR_RUNTIME_JSON='{0}'",
            found.display()
        ),
        None => "; no OpenXR runtime is set as active".to_owned(),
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

/// A hand, when every joint's place and turn are known, with the joints
/// the headset really sees marked tracked (both place and turn tracked,
/// not the runtime's guess).
fn hand(joints: &oxr::HandJointLocations) -> Option<Hand> {
    if joints
        .iter()
        .any(|joint| !joint.location_flags.contains(valid()))
    {
        return None;
    }
    let mut hand = Hand {
        joints: [Pose::IDENTITY; HAND_JOINTS],
        tracked: 0,
    };
    let seen =
        oxr::SpaceLocationFlags::POSITION_TRACKED | oxr::SpaceLocationFlags::ORIENTATION_TRACKED;
    for (i, joint) in joints.iter().enumerate().take(HAND_JOINTS) {
        hand.joints[i] = pose(&joint.pose);
        if joint.location_flags.contains(seen) {
            hand.tracked |= 1 << i;
        }
    }
    Some(hand)
}

/// A body tracker (`XR_FB_body_tracking`), with the legs when the runtime
/// has `XR_META_body_tracking_full_body`. The openxr crate has no safe
/// wrapper for it, so it calls the extension's functions itself.
struct BodyTracker {
    handle: oxr::sys::BodyTrackerFB,
    fns: oxr::raw::BodyTrackingFB,
    full: bool,
}

/// Where each of our body joints is in the runtime's joint list (the
/// first 70 are the same in both joint sets).
fn body_joint_indices() -> [(BodyJoint, i32); BODY_JOINTS] {
    use oxr::sys::{BodyJointFB as F, FullBodyJointMETA as M};
    [
        (BodyJoint::Hips, F::HIPS.into_raw()),
        (BodyJoint::SpineLower, F::SPINE_LOWER.into_raw()),
        (BodyJoint::SpineMiddle, F::SPINE_MIDDLE.into_raw()),
        (BodyJoint::SpineUpper, F::SPINE_UPPER.into_raw()),
        (BodyJoint::Chest, F::CHEST.into_raw()),
        (BodyJoint::Neck, F::NECK.into_raw()),
        (BodyJoint::Head, F::HEAD.into_raw()),
        (BodyJoint::LeftShoulder, F::LEFT_SHOULDER.into_raw()),
        (BodyJoint::LeftUpperArm, F::LEFT_ARM_UPPER.into_raw()),
        (BodyJoint::LeftLowerArm, F::LEFT_ARM_LOWER.into_raw()),
        (BodyJoint::LeftWrist, F::LEFT_HAND_WRIST.into_raw()),
        (BodyJoint::RightShoulder, F::RIGHT_SHOULDER.into_raw()),
        (BodyJoint::RightUpperArm, F::RIGHT_ARM_UPPER.into_raw()),
        (BodyJoint::RightLowerArm, F::RIGHT_ARM_LOWER.into_raw()),
        (BodyJoint::RightWrist, F::RIGHT_HAND_WRIST.into_raw()),
        (BodyJoint::LeftUpperLeg, M::LEFT_UPPER_LEG.into_raw()),
        (BodyJoint::LeftLowerLeg, M::LEFT_LOWER_LEG.into_raw()),
        (BodyJoint::LeftAnkle, M::LEFT_FOOT_ANKLE.into_raw()),
        (BodyJoint::LeftBall, M::LEFT_FOOT_BALL.into_raw()),
        (BodyJoint::RightUpperLeg, M::RIGHT_UPPER_LEG.into_raw()),
        (BodyJoint::RightLowerLeg, M::RIGHT_LOWER_LEG.into_raw()),
        (BodyJoint::RightAnkle, M::RIGHT_FOOT_ANKLE.into_raw()),
        (BodyJoint::RightBall, M::RIGHT_FOOT_BALL.into_raw()),
    ]
}

impl BodyTracker {
    fn create(
        session: &oxr::Session<oxr::AnyGraphics>,
        fns: oxr::raw::BodyTrackingFB,
        full: bool,
    ) -> Result<Self, oxr::sys::Result> {
        let info = oxr::sys::BodyTrackerCreateInfoFB {
            ty: oxr::sys::BodyTrackerCreateInfoFB::TYPE,
            next: std::ptr::null(),
            body_joint_set: if full {
                oxr::sys::BodyJointSetFB::FULL_BODY_M
            } else {
                oxr::sys::BodyJointSetFB::DEFAULT
            },
        };
        let mut handle = <oxr::sys::BodyTrackerFB as oxr::sys::Handle>::NULL;
        // SAFETY: the session is live, `info` is a valid create info with
        // no chain, and `handle` is written by the runtime on success.
        let result = unsafe { (fns.create_body_tracker)(session.as_raw(), &info, &mut handle) };
        if result.into_raw() < 0 {
            return Err(result);
        }
        Ok(Self { handle, fns, full })
    }

    /// The body now, if the runtime tracks it: joints it knows the place
    /// and turn of are valid; tracked when it measures both.
    fn locate(&self, base: &oxr::Space, time: oxr::Time) -> Option<Body> {
        let count = if self.full {
            oxr::sys::FullBodyJointMETA::COUNT.into_raw()
        } else {
            oxr::sys::BodyJointFB::COUNT.into_raw()
        } as usize;
        let mut joints = vec![
            oxr::sys::BodyJointLocationFB {
                location_flags: oxr::SpaceLocationFlags::EMPTY,
                pose: oxr::Posef::IDENTITY,
            };
            count
        ];
        let info = oxr::sys::BodyJointsLocateInfoFB {
            ty: oxr::sys::BodyJointsLocateInfoFB::TYPE,
            next: std::ptr::null(),
            base_space: base.as_raw(),
            time,
        };
        let mut locations = oxr::sys::BodyJointLocationsFB {
            ty: oxr::sys::BodyJointLocationsFB::TYPE,
            next: std::ptr::null_mut(),
            is_active: oxr::sys::FALSE,
            confidence: 0.0,
            joint_count: count as u32,
            joint_locations: joints.as_mut_ptr(),
            skeleton_changed_count: 0,
            time: oxr::Time::from_nanos(0),
        };
        // SAFETY: the tracker is live; `locations` points at `count` joint
        // slots that outlive the call, as the joint set asks for.
        let result = unsafe { (self.fns.locate_body_joints)(self.handle, &info, &mut locations) };
        if result.into_raw() < 0 || locations.is_active == oxr::sys::FALSE {
            return None;
        }
        let mut body = Body {
            joints: [Pose::IDENTITY; BODY_JOINTS],
            valid: 0,
            tracked: 0,
        };
        let seen = oxr::SpaceLocationFlags::POSITION_TRACKED
            | oxr::SpaceLocationFlags::ORIENTATION_TRACKED;
        for (joint, index) in body_joint_indices() {
            let Some(location) = joints.get(index as usize) else {
                continue;
            };
            if location.location_flags.contains(valid()) {
                body.joints[joint as usize] = pose(&location.pose);
                body.valid |= joint.bit();
                if location.location_flags.contains(seen) {
                    body.tracked |= joint.bit();
                }
            }
        }
        (body.valid & BodyJoint::Hips.bit() != 0).then_some(body)
    }
}

impl Drop for BodyTracker {
    fn drop(&mut self) {
        // SAFETY: made by `create` and destroyed once, here, while its
        // session lives (`Link` declares the tracker before the session).
        unsafe {
            (self.fns.destroy_body_tracker)(self.handle);
        }
    }
}

/// The plain layout every runtime has. With hand tracking on, a runtime
/// can answer it with the tracked hand itself (WiVRn's hand interaction:
/// a "controller" whose trigger never moves), so it counts as a
/// controller only when the runtime has no hand tracking.
const SIMPLE_PROFILE: &str = "/interaction_profiles/khr/simple_controller";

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
    /// Needs `XR_META_touch_controller_plus` (Quest 3's controllers).
    touch_plus: bool,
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
            profile: "/interaction_profiles/meta/touch_controller_plus",
            inputs: touch.clone(),
            touch_plus: true,
        },
        Layout {
            profile: "/interaction_profiles/oculus/touch_controller",
            inputs: touch,
            touch_plus: false,
        },
        Layout {
            profile: "/interaction_profiles/valve/index_controller",
            inputs: index,
            touch_plus: false,
        },
        Layout {
            profile: SIMPLE_PROFILE,
            inputs: simple,
            touch_plus: false,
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
        // Known but not seen: the runtime's guess.
        assert_eq!(hand(&joints).map(|hand| hand.tracked), Some(0));
        joints[3].location_flags = valid()
            | oxr::SpaceLocationFlags::POSITION_TRACKED
            | oxr::SpaceLocationFlags::ORIENTATION_TRACKED;
        assert_eq!(hand(&joints).map(|hand| hand.tracked), Some(1 << 3));
        joints[7].location_flags = oxr::SpaceLocationFlags::ORIENTATION_VALID;
        assert!(hand(&joints).is_none());
    }
}
