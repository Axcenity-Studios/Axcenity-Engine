//! A headset a game is played in (VR play, VR1): the session that shows
//! the game's scene, where [`OpenXrHeadset`](super::OpenXrHeadset) is the
//! one motion capture reads.
//!
//! The two differ in who draws and who paces. A play session is made on
//! the renderer's own graphics device (a headset's runtime only shows
//! pictures drawn on a device it helped make), has a swapchain an eye the
//! renderer draws the scene into, and is driven by the game's own frame
//! loop: [`PlaySession::begin_frame`] waits until the runtime wants the
//! next frame, which is what paces the game at the headset's rate, and
//! says where each eye will be when that frame is shown.
//!
//! In order:
//!
//! 1. [`PlayHeadset::open`] finds the runtime and the headset. With WiVRn
//!    it waits until the headset has connected.
//! 2. The renderer opens its device through [`PlayHeadset::instance`] and
//!    [`PlayHeadset::system`] and makes the session on it (`render`'s
//!    `Renderer::on_headset`; this crate has no renderer).
//! 3. [`PlayHeadset::start`] takes that session and makes the eyes'
//!    swapchains, which the renderer wraps ([`PlaySession::swapchains`]).
//! 4. Each frame: `begin_frame`, draw both eyes, `end_frame`.
//!
//! One OpenXR session runs at a time in a process: a motion capture
//! headset must be dropped before a play session starts.

use std::time::{Duration, Instant};

use ::openxr as oxr;

use super::play_input::{PlayController, PlayInput};
use super::{ConnectError, failed, hand, pose, runtime_hint, valid};
use crate::frame::{Hand, HandSide, Pose};

/// A headset found and ready for a session, before there are graphics.
pub struct PlayHeadset {
    instance: oxr::Instance,
    system: oxr::SystemId,
    eye_size: (u32, u32),
    blend: oxr::EnvironmentBlendMode,
    hand_tracking: bool,
    touch_plus: bool,
    /// Whether the runtime reads bare hands as a layout of their own
    /// (`XR_EXT_hand_interaction`).
    hand_interaction: bool,
    runtime: String,
    name: String,
}

/// The longest application name OpenXR takes, in bytes, less its end.
const NAME_BYTES: usize = 127;

/// `name` cut to what OpenXR takes, at a whole character.
fn application_name(name: &str) -> &str {
    let mut end = name.len().min(NAME_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

/// How the game's picture goes over the room: not at all when the runtime
/// can (a VR game replaces the room), else the runtime's first choice
/// (see-through glasses can only add light).
fn play_blend(modes: &[oxr::EnvironmentBlendMode]) -> oxr::EnvironmentBlendMode {
    if modes.contains(&oxr::EnvironmentBlendMode::OPAQUE) {
        oxr::EnvironmentBlendMode::OPAQUE
    } else {
        modes
            .first()
            .copied()
            .unwrap_or(oxr::EnvironmentBlendMode::OPAQUE)
    }
}

/// The OpenXR loader's file name on this system.
const LOADER: &str = if cfg!(target_os = "windows") {
    "openxr_loader.dll"
} else if cfg!(target_os = "macos") {
    "libopenxr_loader.dylib"
} else {
    "libopenxr_loader.so.1"
};

/// The OpenXR loader: the system's, else one shipped beside the program
/// (VR8: Windows has no system-wide loader, so a built game carries its
/// own, and Windows looks beside the program by itself; on Linux, where
/// the system's is the rule, the program's folder isn't searched unless
/// asked).
fn loader() -> Result<oxr::Entry, ConnectError> {
    // SAFETY: the system's OpenXR loader conforms to the specification
    // (it is the Khronos loader every runtime installs).
    let system = match unsafe { oxr::Entry::load(&()) } {
        Ok(entry) => return Ok(entry),
        Err(err) => err.to_string(),
    };
    let beside = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(LOADER)))
        .filter(|file| file.is_file());
    if let Some(file) = beside {
        // SAFETY: a loader shipped with the game is the Khronos loader
        // too (Build Game copies it from beside the editor's player).
        if let Ok(entry) = unsafe { oxr::Entry::load_from(&file, &()) } {
            return Ok(entry);
        }
    }
    Err(ConnectError::NoLoader(system))
}

/// On Linux, when no OpenXR runtime is set as the active one but one is
/// installed (WiVRn as a Flatpak sets none), names the first found as the
/// one to use for this run of the program, and says which. Nothing is
/// written to the person's settings. Does nothing when a runtime is
/// active, when `XR_RUNTIME_JSON` is set, or on other systems (Windows
/// keeps the active runtime in the registry).
///
/// It sets an environment variable, which is only sound while nothing
/// else can be reading the environment: it does nothing unless this is
/// the program's only thread, so call it first thing in `main`.
pub fn adopt_installed_runtime() -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "linux") || super::has_active_runtime() {
        return None;
    }
    let found = super::installed_runtimes().into_iter().next()?;
    let threads = std::fs::read_dir("/proc/self/task").ok()?.count();
    if threads != 1 {
        return None;
    }
    // SAFETY: this is the only thread (counted above), so nothing reads
    // or writes the environment while it changes.
    unsafe { std::env::set_var("XR_RUNTIME_JSON", &found) };
    Some(found)
}

impl PlayHeadset {
    /// Finds the system's OpenXR runtime and its headset, for a game
    /// called `game`. Blocks: WiVRn answers only once the headset has
    /// connected to it, so call this off the window's thread.
    pub fn open(game: &str) -> Result<Self, ConnectError> {
        let entry = loader()?;
        let no_runtime =
            |err: oxr::sys::Result| ConnectError::NoRuntime(format!("{err}{}", runtime_hint()));
        let available = entry.enumerate_extensions().map_err(no_runtime)?;
        if !available.khr_vulkan_enable2 {
            return Err(ConnectError::Failed(
                "the OpenXR runtime can't show a Vulkan game (no XR_KHR_vulkan_enable2)".to_owned(),
            ));
        }
        let mut wanted = oxr::ExtensionSet::default();
        wanted.khr_vulkan_enable2 = true;
        // The wearer's own hands, where the runtime sees them (VR3).
        wanted.ext_hand_tracking = available.ext_hand_tracking;
        // Quest 3's controllers, by their own layout where the runtime
        // has it (VR4).
        wanted.meta_touch_controller_plus = available.meta_touch_controller_plus;
        // A bare hand's ray and pinch, by the runtime's own reading of the
        // hand (controller-free play, H1).
        wanted.ext_hand_interaction = available.ext_hand_interaction;
        let instance = entry
            .create_instance(
                &oxr::ApplicationInfo {
                    application_name: application_name(game),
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
        let runtime = instance
            .properties()
            .map(|properties| format!("{} {}", properties.runtime_name, properties.runtime_version))
            .map_err(failed)?;
        let system = instance
            .system(oxr::FormFactor::HEAD_MOUNTED_DISPLAY)
            .map_err(|err| ConnectError::NoHeadset(err.to_string()))?;
        let name = instance
            .system_properties(system)
            .map(|properties| properties.system_name)
            .map_err(failed)?;
        let hand_tracking =
            available.ext_hand_tracking && instance.supports_hand_tracking(system).unwrap_or(false);
        let stereo = oxr::ViewConfigurationType::PRIMARY_STEREO;
        let views = instance
            .enumerate_view_configuration_views(system, stereo)
            .map_err(failed)?;
        let [left, right] = views.as_slice() else {
            return Err(ConnectError::Failed(format!(
                "{name} has {} views, not two eyes",
                views.len()
            )));
        };
        // One size for both eyes, so one set of the renderer's targets
        // draws either.
        let eye_size = (
            left.recommended_image_rect_width
                .max(right.recommended_image_rect_width),
            left.recommended_image_rect_height
                .max(right.recommended_image_rect_height),
        );
        let blend = play_blend(
            &instance
                .enumerate_environment_blend_modes(system, stereo)
                .unwrap_or_default(),
        );
        Ok(Self {
            instance,
            system,
            eye_size,
            blend,
            hand_tracking,
            touch_plus: available.meta_touch_controller_plus,
            hand_interaction: available.ext_hand_interaction,
            runtime,
            name,
        })
    }

    /// The OpenXR instance, for the renderer to open its device through.
    pub fn instance(&self) -> &oxr::Instance {
        &self.instance
    }

    /// The headset, as the instance names it.
    pub fn system(&self) -> oxr::SystemId {
        self.system
    }

    /// The size the runtime recommends for each eye's picture, in pixels.
    pub fn eye_size(&self) -> (u32, u32) {
        self.eye_size
    }

    /// The headset's name, as the runtime gives it.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The runtime's name and version.
    pub fn runtime(&self) -> &str {
        &self.runtime
    }

    /// Whether the headset tracks the wearer's bare hands
    /// (`XR_EXT_hand_tracking`).
    pub fn tracks_hands(&self) -> bool {
        self.hand_tracking
    }

    /// Starts playing on `session` (made by the renderer on its own
    /// device, with its frame `waiter` and `stream`): makes each eye's
    /// swapchain, `size` pixels in Vulkan format `format`, and the spaces
    /// eyes are found in.
    pub fn start(
        self,
        session: oxr::Session<oxr::Vulkan>,
        waiter: oxr::FrameWaiter,
        stream: oxr::FrameStream<oxr::Vulkan>,
        format: u32,
        size: (u32, u32),
    ) -> Result<PlaySession, ConnectError> {
        let swapchain = || {
            session
                .create_swapchain(&oxr::SwapchainCreateInfo {
                    create_flags: oxr::SwapchainCreateFlags::EMPTY,
                    usage_flags: oxr::SwapchainUsageFlags::COLOR_ATTACHMENT
                        | oxr::SwapchainUsageFlags::SAMPLED,
                    format,
                    sample_count: 1,
                    width: size.0,
                    height: size.1,
                    face_count: 1,
                    array_size: 1,
                    mip_count: 1,
                })
                .map_err(|err| ConnectError::Failed(format!("an eye's swapchain: {err}")))
        };
        let eyes = [swapchain()?, swapchain()?];
        // The floor under the middle of the room, or where the headset
        // started when the runtime has no floor.
        let (stage, floor_level) = match session
            .create_reference_space(oxr::ReferenceSpaceType::STAGE, oxr::Posef::IDENTITY)
        {
            Ok(stage) => (stage, true),
            Err(_) => (
                session
                    .create_reference_space(oxr::ReferenceSpaceType::LOCAL, oxr::Posef::IDENTITY)
                    .map_err(failed)?,
                false,
            ),
        };
        let head = session
            .create_reference_space(oxr::ReferenceSpaceType::VIEW, oxr::Posef::IDENTITY)
            .map_err(failed)?;
        // A runtime that offers hand tracking and then can't make a
        // tracker (the headset's hand tracking is switched off) plays
        // without hands.
        let hands = if self.hand_tracking {
            session
                .create_hand_tracker(oxr::Hand::LEFT)
                .and_then(|left| Ok([left, session.create_hand_tracker(oxr::Hand::RIGHT)?]))
                .ok()
        } else {
            None
        };
        // A game is still seen and played from the window's keys when
        // the controllers can't be set up.
        let mut notes = Vec::new();
        let input = match PlayInput::new(
            &self.instance,
            &session,
            self.touch_plus,
            self.hand_interaction,
        ) {
            Ok((input, refused)) => {
                notes.extend(refused);
                Some(input)
            }
            Err(err) => {
                notes.push(format!("no controllers: {err}"));
                None
            }
        };
        Ok(PlaySession {
            eyes,
            hands,
            input,
            notes,
            stage,
            head,
            stream,
            waiter,
            session,
            instance: self.instance,
            size,
            blend: self.blend,
            floor_level,
            running: false,
            focused: false,
            ended: false,
        })
    }
}

/// One eye for a frame: where it will be when the frame is shown, in the
/// room (metres, +Y up), and its picture's edges as angles from straight
/// ahead in radians (`left` and `down` are usually negative).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayEye {
    pub pose: Pose,
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

/// A frame the runtime is waiting for, between
/// [`PlaySession::begin_frame`] and [`PlaySession::end_frame`].
pub struct PlayFrame {
    time: oxr::Time,
    views: Vec<oxr::View>,
    /// The point between the eyes, in the room. `None` while the headset
    /// has lost tracking.
    pub head: Option<Pose>,
    /// Left, then right. `None` when the runtime wants nothing drawn (the
    /// headset is off the head) or doesn't know where the eyes are.
    pub eyes: Option<[PlayEye; 2]>,
    /// The picture of each eye's swapchain to draw into, held for this
    /// frame. `Some` exactly when `eyes` is.
    pub pictures: Option<[usize; 2]>,
    /// The wearer's hands in the room, left then right, where the runtime
    /// expects them when the frame is shown. `None` for a hand it can't
    /// find, and for both on a headset without hand tracking.
    pub hands: [Option<Hand>; 2],
    /// The controllers, left then right. `None` for a hand that holds
    /// none, and for both while the wearer's input isn't the game's (the
    /// runtime's menu is open).
    pub controllers: [Option<PlayController>; 2],
    /// How long the runtime made the game wait for this frame (its pacing),
    /// and then for the eyes' pictures to be free, for the log's frame
    /// times.
    pub waited: Duration,
    pub pictures_waited: Duration,
    /// How often the headset shows a frame (its refresh rate's period).
    pub period: Duration,
}

/// What [`PlaySession::begin_frame`] found.
pub enum PlayStep {
    /// A frame to draw (or not: see [`PlayFrame::eyes`]) and end.
    Frame(Box<PlayFrame>),
    /// The headset isn't showing the game now (not on yet, or asleep):
    /// nothing was waited for, so the caller paces itself and asks again.
    Idle,
    /// The runtime ended the session: the wearer quit from the headset's
    /// menu, or the runtime is closing.
    Ended,
}

/// A game being played in a headset.
pub struct PlaySession {
    // Fields drop in this order: what was made from the session first.
    eyes: [oxr::Swapchain<oxr::Vulkan>; 2],
    hands: Option<[oxr::HandTracker; 2]>,
    input: Option<PlayInput>,
    /// What didn't work while starting, for the log.
    notes: Vec<String>,
    stage: oxr::Space,
    head: oxr::Space,
    stream: oxr::FrameStream<oxr::Vulkan>,
    waiter: oxr::FrameWaiter,
    session: oxr::Session<oxr::Vulkan>,
    instance: oxr::Instance,
    size: (u32, u32),
    blend: oxr::EnvironmentBlendMode,
    floor_level: bool,
    running: bool,
    focused: bool,
    ended: bool,
}

impl PlaySession {
    /// Each eye's swapchain (left, then right), for the renderer to wrap
    /// its pictures.
    pub fn swapchains(&self) -> [&oxr::Swapchain<oxr::Vulkan>; 2] {
        [&self.eyes[0], &self.eyes[1]]
    }

    /// Each eye's picture size in pixels.
    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Whether heights are above the room's floor (OpenXR's stage space).
    /// Otherwise they're above where the headset was when the session
    /// started, and the floor is the caller's guess.
    pub fn floor_level(&self) -> bool {
        self.floor_level
    }

    /// Whether the wearer's bare hands are tracked
    /// ([`PlayFrame::hands`]).
    pub fn tracks_hands(&self) -> bool {
        self.hands.is_some()
    }

    /// What didn't work while the session started and it goes on
    /// without (a controller layout the runtime refused): taken once,
    /// for the log.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Buzzes `side`'s controller for `seconds` at `strength` (0 to 1).
    pub fn pulse(&self, side: HandSide, seconds: f32, strength: f32) {
        if let Some(input) = &self.input {
            input.pulse(&self.session, side, seconds, strength);
        }
    }

    /// Whether the wearer is in the game: the headset is on and nothing
    /// of the runtime's (its menu) is over it.
    pub fn focused(&self) -> bool {
        self.focused
    }

    /// Reads what the runtime has to say, then waits until it wants the
    /// next frame and begins it: the wait is what holds the game to the
    /// headset's rate. Every [`PlayStep::Frame`] must be handed to
    /// [`PlaySession::end_frame`].
    pub fn begin_frame(&mut self) -> Result<PlayStep, ConnectError> {
        self.read_events()?;
        if self.ended {
            return Ok(PlayStep::Ended);
        }
        if !self.running {
            return Ok(PlayStep::Idle);
        }
        let asked = Instant::now();
        let state = self.waiter.wait().map_err(failed)?;
        let waited = asked.elapsed();
        self.stream.begin().map_err(failed)?;
        let time = state.predicted_display_time;
        let mut frame = PlayFrame {
            time,
            views: Vec::new(),
            head: None,
            eyes: None,
            pictures: None,
            hands: [None; 2],
            controllers: [None; 2],
            waited,
            pictures_waited: Duration::ZERO,
            period: Duration::from_nanos(state.predicted_display_period.as_nanos().max(0) as u64),
        };
        // The controllers are read whether or not the frame is drawn: a
        // button let go while the headset is off must still be let go.
        if let Some(input) = &self.input
            && self.focused
        {
            frame.controllers = input.read(&self.session, &self.stage, time);
        }
        if !state.should_render {
            return Ok(PlayStep::Frame(Box::new(frame)));
        }
        frame.head = self
            .head
            .locate(&self.stage, time)
            .ok()
            .filter(|location| location.location_flags.contains(valid()))
            .map(|location| pose(&location.pose));
        if let Some(trackers) = &self.hands {
            for side in HandSide::BOTH {
                frame.hands[side.index()] = self
                    .stage
                    .locate_hand_joints(&trackers[side.index()], time)
                    .ok()
                    .flatten()
                    .and_then(|joints| hand(&joints));
            }
        }
        let stereo = oxr::ViewConfigurationType::PRIMARY_STEREO;
        let (flags, views) = self
            .session
            .locate_views(stereo, time, &self.stage)
            .map_err(failed)?;
        let known = flags
            .contains(oxr::ViewStateFlags::POSITION_VALID | oxr::ViewStateFlags::ORIENTATION_VALID);
        let [left, right] = views.as_slice() else {
            return Ok(PlayStep::Frame(Box::new(frame)));
        };
        if !known {
            return Ok(PlayStep::Frame(Box::new(frame)));
        }
        let eye = |view: &oxr::View| PlayEye {
            pose: pose(&view.pose),
            left: view.fov.angle_left,
            right: view.fov.angle_right,
            up: view.fov.angle_up,
            down: view.fov.angle_down,
        };
        frame.eyes = Some([eye(left), eye(right)]);
        // A picture of each eye's swapchain, the renderer's until the
        // frame ends.
        let mut pictures = [0; 2];
        let asked = Instant::now();
        for (picture, swapchain) in pictures.iter_mut().zip(&mut self.eyes) {
            let acquired = swapchain.acquire_image().and_then(|index| {
                swapchain.wait_image(oxr::Duration::INFINITE)?;
                Ok(index)
            });
            match acquired {
                Ok(index) => *picture = index as usize,
                Err(err) => {
                    // Whatever was begun must be ended.
                    let _ = self.stream.end(time, self.blend, &[]);
                    return Err(failed(err));
                }
            }
        }
        frame.pictures_waited = asked.elapsed();
        frame.pictures = Some(pictures);
        frame.views = views;
        Ok(PlayStep::Frame(Box::new(frame)))
    }

    /// Ends `frame`. With `drawn`, both eyes' pictures were drawn (the
    /// work is on its way to the GPU) and the runtime shows them, placed
    /// where [`PlayFrame::eyes`] said; without, it shows nothing new.
    pub fn end_frame(&mut self, frame: PlayFrame, drawn: bool) -> Result<(), ConnectError> {
        if frame.pictures.is_some() {
            for swapchain in &mut self.eyes {
                swapchain.release_image().map_err(failed)?;
            }
        }
        let [left, right] = frame.views.as_slice() else {
            return self.stream.end(frame.time, self.blend, &[]).map_err(failed);
        };
        if !drawn || frame.pictures.is_none() {
            return self.stream.end(frame.time, self.blend, &[]).map_err(failed);
        }
        let rect = oxr::Rect2Di {
            offset: oxr::Offset2Di { x: 0, y: 0 },
            extent: oxr::Extent2Di {
                width: self.size.0 as i32,
                height: self.size.1 as i32,
            },
        };
        let view = |view: &oxr::View, swapchain| {
            oxr::CompositionLayerProjectionView::new()
                .pose(view.pose)
                .fov(view.fov)
                .sub_image(
                    oxr::SwapchainSubImage::new()
                        .swapchain(swapchain)
                        .image_array_index(0)
                        .image_rect(rect),
                )
        };
        let views = [view(left, &self.eyes[0]), view(right, &self.eyes[1])];
        let layer = oxr::CompositionLayerProjection::new()
            .space(&self.stage)
            .views(&views);
        self.stream
            .end(frame.time, self.blend, &[&layer])
            .map_err(failed)
    }

    /// Asks the runtime to end the session (the game is closing):
    /// [`PlaySession::begin_frame`] answers [`PlayStep::Ended`] once it has.
    pub fn request_exit(&self) {
        if self.running {
            let _ = self.session.request_exit();
        }
    }

    /// Follows the session's state: begins it when the runtime is ready,
    /// ends it when the runtime stops it.
    fn read_events(&mut self) -> Result<(), ConnectError> {
        let mut events = oxr::EventDataBuffer::new();
        while let Some(event) = self.instance.poll_event(&mut events).map_err(failed)? {
            match event {
                oxr::Event::SessionStateChanged(change) => {
                    let state = change.state();
                    match state {
                        oxr::SessionState::READY => {
                            self.session
                                .begin(oxr::ViewConfigurationType::PRIMARY_STEREO)
                                .map_err(failed)?;
                            self.running = true;
                        }
                        oxr::SessionState::STOPPING => {
                            self.session.end().map_err(failed)?;
                            self.running = false;
                        }
                        oxr::SessionState::EXITING | oxr::SessionState::LOSS_PENDING => {
                            self.running = false;
                            self.ended = true;
                        }
                        _ => {}
                    }
                    self.focused = state == oxr::SessionState::FOCUSED;
                }
                oxr::Event::InstanceLossPending(_) => {
                    self.running = false;
                    self.ended = true;
                }
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_game_name_is_cut_at_a_whole_character() {
        assert_eq!(application_name("Overgrown Street"), "Overgrown Street");
        let long = "é".repeat(100);
        let cut = application_name(&long);
        assert!(cut.len() <= NAME_BYTES);
        assert_eq!(cut.chars().count(), 63, "126 bytes of two-byte letters");
    }

    #[test]
    fn a_game_replaces_the_room_where_the_runtime_can() {
        use oxr::EnvironmentBlendMode as Blend;
        assert_eq!(
            play_blend(&[Blend::ALPHA_BLEND, Blend::OPAQUE]),
            Blend::OPAQUE
        );
        assert_eq!(play_blend(&[Blend::ADDITIVE]), Blend::ADDITIVE);
        assert_eq!(play_blend(&[]), Blend::OPAQUE);
    }
}
