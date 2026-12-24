//! Playing a game in a VR headset (VR play): the headset's session, where
//! its eyes and the wearer's hands are in the game's world each frame, its
//! controllers as the game's gamepad, how the wearer moves, and the panel
//! the game's screen UI stands on.
//!
//! Two hosts play a game this way and share this crate: the player
//! (`--vr`) and the editor (Play > VR Headset). A host makes a [`Vr`] with
//! [`start`], and each frame calls [`Vr::begin`], the input and movement
//! hooks its frame schedule has places for, and [`Vr::draw`].
//!
//! The headset is reached through the system's OpenXR runtime (WiVRn,
//! SteamVR, Meta Quest Link), found at run time, on Windows and Linux.
//! `axcenity_xr`'s play session owns the frame timing and the eyes;
//! `axcenity_render` opens the graphics device the runtime asks for and
//! draws each eye; this crate joins them and places the room in the
//! world.
//!
//! In a game with a character, its body is the wearer's (`rig.rs`): the
//! room is placed by the body, the wearer's own steps walk it, and what
//! moves it carries them along. Their head is then the game's camera, for
//! scripts, sound and streaming, and their own body isn't drawn: they see
//! their hands (`hands.rs`).
//!
//! Without a character, or while scripts hold the camera (a cutscene),
//! the room is placed under the game's camera instead: the wearer's head
//! starts where that camera is, standing on the ground 1.63 m below it
//! and facing the way it faces, and whatever moves the camera (the fly
//! camera's keys, a cutscene) carries the room along. Walking and looking
//! around in the room moves and turns the eyes from there.
//!
//! The controllers are the game's gamepad (`controllers.rs`). The two
//! movement types, turning and the comfort settings are in `moving.rs`, and
//! what the teleport hand points at is drawn by `pointer.rs`. The game's
//! screen UI stands on a panel in front of the wearer, which a hand
//! points at and its trigger clicks (`panel.rs`)
//! (`docs/research/vr-play/README.md`).

// Only Windows and Linux have a headset to drive; elsewhere the pieces below
// are built for their tests and nothing calls them.
#![cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]

use axcenity_render::glam::{Quat, Vec3};
use axcenity_render::{Camera, EyeView};

mod bare;
mod bare_moves;
mod controllers;
mod frame_times;
mod guides;
mod hands;
mod moving;
mod palm_menu;
mod panel;
mod pointer;
mod rig;

/// Units per metre: the 1.75 m default humanoid is 5 units tall.
pub const UNITS_PER_METRE: f32 = axcenity_project::STUDS_PER_METRE;

/// How high a standing wearer's eyes are taken to be above the ground the
/// game's camera stands for, in metres: the default humanoid's.
pub const EYE_HEIGHT: f32 = 1.63;

/// One eye as the headset tracks it: in the room (metres, +Y up), with
/// its picture's edges as angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomEye {
    pub position: Vec3,
    pub orientation: Quat,
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

/// Where the wearer's head was when the room was lined up with the game's
/// camera: that spot on the floor, and the way the head faced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Centre {
    /// The head's place in the room, at floor height (y is 0).
    floor: Vec3,
    /// The head's heading in the room, in radians about +Y.
    yaw: f32,
}

/// A direction's heading about +Y in radians, 0 looking down -Z, growing
/// to the left (a turn about +Y). `None` looking straight up or down.
fn heading(forward: Vec3) -> Option<f32> {
    let flat = Vec3::new(forward.x, 0.0, forward.z);
    (flat.length_squared() > 1e-6).then(|| (-flat.x).atan2(-flat.z))
}

impl Centre {
    /// Lines the room up on a head at `position`, turned `orientation`.
    /// A head looking straight up or down keeps the room's own heading.
    pub fn at(position: Vec3, orientation: Quat) -> Self {
        Self {
            floor: Vec3::new(position.x, 0.0, position.z),
            yaw: heading(orientation * Vec3::NEG_Z).unwrap_or(0.0),
        }
    }
}

/// The room in the world: where a spot of its floor is, how it's turned,
/// and whether the headset's heights are above the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    /// The world point `floor` is at: under the game's camera, or the
    /// character's feet.
    ground: Vec3,
    /// The room's turn in the world, about +Y.
    turn: Quat,
    /// The spot on the room's floor (y is 0) that is at `ground`.
    floor: Vec3,
    /// Added to the headset's heights: its eye height when they're
    /// measured from where the head started, not from the floor.
    lift: f32,
}

impl Room {
    /// The room for a frame the game draws from `camera`, lined up on
    /// `centre`. `floor_level` says the headset's heights are above the
    /// floor (OpenXR's stage space).
    pub fn under(camera: &Camera, centre: Centre, floor_level: bool) -> Self {
        let yaw = heading(camera.look_at - camera.position).unwrap_or(0.0);
        Self {
            ground: camera.position - Vec3::Y * (EYE_HEIGHT * UNITS_PER_METRE),
            turn: Quat::from_rotation_y(yaw - centre.yaw),
            floor: centre.floor,
            lift: if floor_level { 0.0 } else { EYE_HEIGHT },
        }
    }

    /// A point of the room (metres) in the world (units).
    pub fn place(&self, position: Vec3) -> Vec3 {
        let from_floor = position - self.floor + Vec3::Y * self.lift;
        self.ground + self.turn * (from_floor * UNITS_PER_METRE)
    }

    /// A turn in the room, in the world.
    pub fn facing(&self, orientation: Quat) -> Quat {
        self.turn * orientation
    }

    /// `eye` in the world, for the renderer.
    pub fn eye(&self, eye: &RoomEye) -> EyeView {
        EyeView {
            position: self.place(eye.position),
            orientation: self.facing(eye.orientation),
            left: eye.left,
            right: eye.right,
            up: eye.up,
            down: eye.down,
        }
    }
}

/// A frame's pointer and clicks for the game's screen UI, from the
/// wearer's hands ([`Vr::ui_input`]).
#[derive(Debug, Default, PartialEq)]
pub struct UiInput {
    /// Where a hand points on the game's screen, in its pixels.
    pub pointer: Option<[f32; 2]>,
    /// Presses (true) and releases of the pointer, in order.
    pub clicks: Vec<bool>,
    /// How far the pointing hand's stick scrolls what the pointer is
    /// over this frame, in pixels down the screen (as a mouse wheel
    /// would): only while the game menu is open, when the sticks have
    /// nothing else to do.
    pub scroll: f32,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod headset {
    use std::path::PathBuf;
    use std::time::Duration;
    use web_time::Instant;

    use std::collections::HashSet;

    use anyhow::{Context, Result};
    use axcenity_assets::Assets;
    use axcenity_character::{Controllers, MoveInput, Standing};
    use axcenity_core::World;
    use axcenity_core::input::{InputEvent, InputKind};
    use axcenity_render::glam::{Quat, Vec3};
    use axcenity_render::{Camera, Capabilities, DrawList, EyeShade, GraphicsSettings, Renderer};
    use axcenity_script::CameraState;
    pub use axcenity_xr::openxr::adopt_installed_runtime;
    use axcenity_xr::openxr::{
        Holding, PlayController, PlayEye, PlayFrame, PlayHeadset, PlaySession, PlayStep,
    };
    use axcenity_xr::{HandSide, Pose};

    use super::bare::{self, BareHand, BareHands};
    use super::bare_moves::{self, BareMoves, Gesturing};
    use super::controllers::{self, Held, Pad};
    use super::frame_times::FrameTimes;
    use super::guides::{self, Guide, Guides};
    use super::moving::{self, Hand, Kept, Mover, Settings, Tracked};
    use super::palm_menu::{self, Palm, PalmMenu};
    use super::panel::{self, Panel, Pointing};
    use super::rig::Rig;
    use super::{Centre, Mirror, Room, RoomEye, UiInput, hands, pointer};

    /// What a frame in the headset comes to.
    pub enum Step {
        /// The runtime waited for this frame and it is begun: run the
        /// game's steps, then [`Vr::draw`].
        Frame,
        /// The headset isn't showing the game: nothing paces the frame.
        Idle,
        /// The wearer quit from the headset, or its runtime closed.
        Ended,
    }

    /// A game being played in a headset.
    pub struct Vr {
        session: PlaySession,
        /// The frame begun and not yet ended.
        frame: Option<PlayFrame>,
        /// Where the room is by the character's body, while the game has
        /// one (`rig.rs`).
        rig: Option<Rig>,
        /// Without one, or while scripts hold the camera: where the head
        /// was when the room was lined up with the game's camera, at the
        /// first frame of that.
        centre: Option<Centre>,
        /// The head in the room, as last tracked.
        head: Option<Pose>,
        /// The controllers as the game's gamepad (`controllers.rs`).
        pad: Pad,
        /// The hands that hold no controller, as rays and pinches
        /// (`bare.rs`), and what they are this frame, left then right.
        bare_hands: BareHands,
        bare: [Option<BareHand>; 2],
        /// When they were last stepped, and whether the log has said
        /// where a bare hand's ray comes from.
        bare_stepped: Instant,
        bare_logged: bool,
        /// Which bare hands are open flat this frame, and their teleport
        /// and snap turn gestures (`bare_moves.rs`).
        bare_flat: [bool; 2],
        bare_moves: BareMoves,
        /// The hand guides beside bare hands (`guides.rs`), and whether the
        /// bare hands walked and turned last frame (so each start counts
        /// once).
        guides: Guides,
        bare_walked: bool,
        bare_turned: bool,
        /// The game menu was open at the last `ui_input`: a bare hand's
        /// pinch then neither teleports nor turns.
        menu_open: bool,
        /// Each hand's pinch (a bare hand's, or its trigger) as last
        /// read for a game's `XRService.Pinched`.
        pinches: bare::Pinches,
        /// The game menu's button on the turning hand's palm
        /// (`palm_menu.rs`): where it shows this frame, and a press not
        /// yet handed to the game as the menu button.
        palm_menu: PalmMenu,
        palm_shown: Option<palm_menu::Shown>,
        palm_pressed: bool,
        /// A bare hand's pinch held on the open menu, which scrolls it.
        pinch_drag: panel::PinchDrag,
        /// How the wearer moves: teleport or smooth, turning, comfort
        /// (`moving.rs`).
        mover: Mover,
        /// Where their movement settings are kept (`vr.json`).
        folder: Option<PathBuf>,
        /// The panel the game's screen UI stands on, and when it last
        /// moved on (`panel.rs`).
        panel: Panel,
        panel_stepped: Instant,
        /// The hand pointing at the panel this frame, and where.
        pointing: Option<(usize, Pointing)>,
        /// The hand that points when both could: the one that clicked
        /// last, at first the hand that doesn't move the wearer.
        ui_hand: usize,
        /// Each hand's trigger, pulled or not, for the UI's clicks.
        ui_down: [bool; 2],
        /// The hand whose trigger is holding a click on the UI. The game
        /// doesn't hear that trigger meanwhile.
        ui_press: Option<usize>,
        /// Whether the pointer's beam and dot are drawn: over something
        /// to click, or with the game menu open.
        ui_shown: bool,
        /// Frames drawn into the headset, and since when they're counted
        /// for the log.
        drawn: u64,
        counted: (Instant, u64),
        /// Whether the game had the headset's focus at the last frame.
        focused: bool,
        /// The room as the last frame was drawn in it, for what scripts
        /// read while the game has no body of the wearer's
        /// ([`Vr::tracked`]).
        drawn_in: Option<Room>,
        /// Where the frames' time goes, for the log's rate line; when the
        /// frame being played began, and when the last one ended.
        times: FrameTimes,
        began_at: Option<Instant>,
        ended_at: Option<Instant>,
        /// A loading screen covers the game ([`Vr::set_covered`]).
        covered: bool,
    }

    /// How often the log says how fast frames reach the headset
    /// (`RUST_LOG=axcenity_vr_play=debug`).
    const RATE_LOGGED_EVERY: Duration = Duration::from_secs(5);

    /// Finds the headset, opens the graphics device its runtime asks for
    /// and makes a renderer and a session on it. `mirror` is a window to
    /// show a copy of the left eye in, with its size in pixels (the
    /// player's window); a host with none (the editor, whose windows are
    /// another device's) reads the copy back instead
    /// (`Renderer::ask_eye_copy`). Blocks until the headset is there
    /// (WiVRn), then as long as any renderer's start: call it off the
    /// window's thread.
    pub fn start(
        mirror: Option<(Mirror, (u32, u32))>,
        title: &str,
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<(Renderer, Vr)> {
        start_if(mirror, title, settings, || true)
    }

    /// [`start`], for a host that may stop waiting for the headset (a
    /// built game that plays on a monitor when no headset answers soon,
    /// VR8). `wanted` is asked once, when the headset has answered and
    /// before anything is made on the mirror's window: `false` lets go of
    /// the headset and fails.
    pub fn start_if(
        mirror: Option<(Mirror, (u32, u32))>,
        title: &str,
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
        wanted: impl FnOnce() -> bool,
    ) -> Result<(Renderer, Vr)> {
        let headset = PlayHeadset::open(title)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .context("no VR headset to play in")?;
        if !wanted() {
            anyhow::bail!("the VR headset answered after the game stopped waiting for it");
        }
        let eye_size = headset.eye_size();
        log::info!(
            "VR headset: {} through {}, {} x {} pixels an eye",
            headset.name(),
            headset.runtime(),
            eye_size.0,
            eye_size.1
        );
        let (mut renderer, link) = Renderer::on_headset(
            mirror,
            headset.instance(),
            headset.system(),
            eye_size,
            settings,
        )
        .context("the headset's graphics couldn't be set up")?;
        let mut session = headset
            .start(
                link.session,
                link.waiter,
                link.stream,
                link.format,
                eye_size,
            )
            .map_err(|err| anyhow::anyhow!("{err}"))
            .context("the headset's session couldn't start")?;
        renderer.set_eye_pictures(session.swapchains())?;
        if !session.tracks_hands() {
            log::info!("the VR headset doesn't track bare hands: hands show with controllers");
        }
        for note in session.take_notes() {
            log::warn!("VR controllers: {note}");
        }
        Ok((
            renderer,
            Vr {
                session,
                frame: None,
                rig: None,
                centre: None,
                head: None,
                pad: Pad::default(),
                bare_hands: BareHands::default(),
                bare: [None; 2],
                bare_stepped: Instant::now(),
                bare_logged: false,
                bare_flat: [false; 2],
                bare_moves: BareMoves::default(),
                guides: Guides::default(),
                bare_walked: false,
                bare_turned: false,
                menu_open: false,
                pinches: bare::Pinches::default(),
                palm_menu: PalmMenu::default(),
                palm_shown: None,
                palm_pressed: false,
                pinch_drag: panel::PinchDrag::default(),
                mover: Mover::default(),
                folder: None,
                panel: Panel::default(),
                panel_stepped: Instant::now(),
                pointing: None,
                ui_hand: 1,
                ui_down: [false; 2],
                ui_press: None,
                ui_shown: false,
                drawn: 0,
                counted: (Instant::now(), 0),
                focused: false,
                drawn_in: None,
                times: FrameTimes::default(),
                began_at: None,
                ended_at: None,
                covered: false,
            },
        ))
    }

    // `controllers.rs` names the buttons without the headset's crate, so
    // it builds everywhere: the two must agree.
    const _: () = {
        use super::controllers::bits;
        use axcenity_xr::frame::buttons;
        assert!(bits::PRIMARY == buttons::PRIMARY && bits::SECONDARY == buttons::SECONDARY);
        assert!(bits::STICK == buttons::THUMBSTICK && bits::MENU == buttons::MENU);
    };

    /// The index fingertip's joint (OpenXR's order).
    const INDEX_TIP: usize = 10;

    /// What a hand holds, for `bare.rs`: a controller, or the bare hand
    /// as the runtime reads it (by its hand layout, or by the plain layout
    /// where hand tracking sees the hand: `tracked`), or nothing.
    fn held(controller: Option<PlayController>, tracked: bool) -> bare::Held {
        let Some(controller) = controller else {
            return bare::Held::Nothing;
        };
        match controller.holding {
            Holding::Hand => bare::Held::Hand {
                aim: controller.aim.map(|aim| (aim.position, aim.orientation)),
                pinch: controller.trigger,
            },
            Holding::Simple if tracked => bare::Held::Hand {
                aim: controller.aim.map(|aim| (aim.position, aim.orientation)),
                pinch: controller.trigger,
            },
            Holding::Simple | Holding::Controller => bare::Held::Controller,
        }
    }

    /// The middle of a standing character's feet, for the renderer's
    /// maths.
    fn feet(standing: &Standing) -> Vec3 {
        Vec3::new(standing.feet.x, standing.feet.y, standing.feet.z)
    }

    fn room_eye(eye: &PlayEye) -> RoomEye {
        RoomEye {
            position: eye.pose.position,
            orientation: eye.pose.orientation,
            left: eye.left,
            right: eye.right,
            up: eye.up,
            down: eye.down,
        }
    }

    impl Vr {
        /// Waits until the headset wants the next frame and begins it.
        pub fn begin(&mut self) -> Result<Step> {
            // A frame left open by an error is closed, showing nothing.
            self.end(false);
            let asked = Instant::now();
            if let Some(ended) = self.ended_at.take() {
                self.times.host += asked - ended;
            }
            let step = self
                .session
                .begin_frame()
                .map_err(|err| anyhow::anyhow!("the VR headset stopped answering: {err}"))?;
            Ok(match step {
                PlayStep::Frame(frame) => {
                    self.times.waited += frame.waited;
                    self.times.pictures += frame.pictures_waited;
                    if !frame.period.is_zero() {
                        self.times.period = frame.period;
                    }
                    self.began_at = Some(Instant::now());
                    self.frame = Some(*frame);
                    self.step_bare_hands();
                    Step::Frame
                }
                PlayStep::Idle => Step::Idle,
                PlayStep::Ended => Step::Ended,
            })
        }

        /// Which hands are bare this frame, and their rays and pinches
        /// (`bare.rs`). A runtime that gives a bare hand the plain
        /// layout gives it a controller's input: it is a hand when hand
        /// tracking sees one there.
        fn step_bare_hands(&mut self) {
            let seconds = self.bare_stepped.elapsed().as_secs_f32().min(0.1);
            self.bare_stepped = Instant::now();
            let Some(frame) = &self.frame else {
                self.bare = [None; 2];
                self.bare_flat = [false; 2];
                return;
            };
            self.bare_flat = frame.hands.map(|hand| {
                hand.is_some_and(|hand| {
                    bare_moves::flat(&hand.joints.map(|joint| joint.position), hand.tracked)
                })
            });
            let joints = frame.hands.map(|hand| {
                hand.map(|hand| bare::Joints {
                    positions: hand.joints.map(|joint| joint.position),
                    tracked: hand.tracked,
                })
            });
            let held = [0, 1].map(|side| held(frame.controllers[side], joints[side].is_some()));
            let head = frame
                .head
                .or(self.head)
                .map(|head| (head.position, head.orientation));
            self.bare = self.bare_hands.step(
                head,
                [joints[0].as_ref(), joints[1].as_ref()],
                held,
                seconds,
            );
            // The menu's button is on the turning hand's palm (the one
            // that doesn't move the wearer), pressed by the other hand's
            // index fingertip, while both are bare.
            let turning = if self.mover.settings.move_hand == Hand::Right {
                0
            } else {
                1
            };
            let both_bare = self.bare.iter().all(Option::is_some);
            let palm = frame.hands[turning]
                .filter(|_| both_bare)
                .map(|hand| hand.joints[0])
                .map(|palm| Palm {
                    position: palm.position,
                    orientation: palm.orientation,
                });
            let tip = frame.hands[1 - turning]
                .filter(|hand| hand.tracked & (1 << INDEX_TIP) != 0)
                .map(|hand| hand.joints[INDEX_TIP].position);
            let (shown, pressed) = self
                .palm_menu
                .step(palm, tip, head.map(|(at, _)| at), seconds);
            self.palm_shown = shown;
            if pressed {
                log::debug!("VR: the menu button on the palm was pressed");
                self.palm_pressed = true;
                self.guides.did(Guide::OpenMenu);
            }
            if !self.bare_logged
                && let Some(hand) = self.bare.iter().flatten().next()
            {
                self.bare_logged = true;
                log::info!(
                    "VR: a bare hand points by {}",
                    if hand.runtime_ray {
                        "the runtime's own ray for it"
                    } else {
                        "a ray worked out from its joints"
                    }
                );
            }
        }

        /// What the controllers did since the last frame, as a gamepad's
        /// events for the game's input (`controllers.rs`). Without a
        /// frame begun (the headset is off, or its menu has the input)
        /// everything they held is let go.
        pub fn input_events(&mut self) -> Vec<InputEvent> {
            let mut controllers = match &self.frame {
                Some(frame) => frame.controllers.map(|controller| {
                    controller.map(|controller| Held {
                        stick: controller.stick,
                        trigger: controller.trigger,
                        squeeze: controller.squeeze,
                        buttons: controller.buttons,
                    })
                }),
                None => [None; 2],
            };
            // A bare hand is the gamepad with nothing held: its pinch is
            // the built-in pointing's and moving's, not a trigger. Only
            // the palm's menu button reaches the game, as the menu
            // button, for one frame.
            let menu = std::mem::take(&mut self.palm_pressed);
            controllers::bare_as_pad(&mut controllers, self.bare.map(|hand| hand.is_some()), menu);
            // A trigger clicking the screen UI isn't the game's too.
            if let Some(hand) = self.ui_press
                && let Some(controller) = &mut controllers[hand]
            {
                controller.trigger = 0.0;
            }
            let swapped = self.mover.settings.move_hand == Hand::Right;
            let events = self.pad.events(controllers, swapped);
            for event in &events {
                match event.kind {
                    InputKind::PadConnected(_) => {
                        log::info!("VR controllers are the game's gamepad");
                    }
                    InputKind::PadDisconnected(_) => {
                        log::info!("VR controllers: put down, or the headset has the input");
                    }
                    InputKind::PadButton { key, pressed, .. } => log::debug!(
                        "VR controllers: {key:?} {}",
                        if pressed { "pressed" } else { "let go" }
                    ),
                    _ => {}
                }
            }
            events
        }

        /// Buzzes the controller in the wearer's left (0) or right (1)
        /// hand for `seconds` at `strength` (0 to 1).
        fn pulse(&self, hand: usize, seconds: f32, strength: f32) {
            let side = if hand == 0 {
                HandSide::Left
            } else {
                HandSide::Right
            };
            self.session.pulse(side, seconds, strength);
        }

        /// Takes the wearer's movement settings from `folder` (the
        /// game's player data folder, `vr.json`), where changes they make
        /// in the headset are kept.
        pub fn keep_settings_in(&mut self, folder: Option<PathBuf>) {
            let settings = Settings::load(folder.as_deref());
            log::info!(
                "VR movement: {:?}, {:?} turns, the {:?} hand moves",
                settings.mode,
                settings.turn,
                settings.move_hand
            );
            self.ui_hand = 1 - settings.move_hand.index();
            self.mover = Mover::new(settings);
            self.folder = folder;
        }

        /// The wearer's movement settings, as a game's scripts see them
        /// (`UserGameSettings`'s `XR` properties).
        pub fn settings(&self) -> Settings {
            self.mover.settings
        }

        /// A change to them, from the game menu's VR page or a script:
        /// it holds from this frame and is kept for the next start.
        pub fn set_settings(&mut self, settings: Settings) {
            if settings.move_hand != self.mover.settings.move_hand {
                self.ui_hand = 1 - settings.move_hand.index();
            }
            self.mover.set(settings);
            settings.save(self.folder.as_deref());
        }

        /// The size the game's screen UI is laid out for: the panel's.
        pub fn screen(&self) -> (u32, u32) {
            panel::PIXELS
        }

        /// The frame's pointer and clicks for the game's screen UI, read
        /// right after the frame began: the panel moves on, a hand aimed
        /// at it is the pointer, and its trigger clicks while the game
        /// menu is open (`menu_open`) or the pointer is on something to
        /// click (`on_control`, as the last frame's layout found it).
        /// Anywhere else the trigger is the game's.
        pub fn ui_input(&mut self, menu_open: bool, on_control: bool) -> UiInput {
            let seconds = self.panel_stepped.elapsed().as_secs_f32();
            self.panel_stepped = Instant::now();
            self.menu_open = menu_open;
            let mut clicks = Vec::new();
            let Some((head, controllers)) = self
                .frame
                .as_ref()
                .map(|frame| (frame.head, frame.controllers))
            else {
                // The headset has the input: what was held is let go.
                if self.ui_press.take().is_some() {
                    clicks.push(false);
                }
                self.pointing = None;
                self.ui_down = [false; 2];
                self.ui_shown = false;
                return UiInput {
                    pointer: None,
                    clicks,
                    scroll: 0.0,
                };
            };
            if let Some(head) = head.or(self.head) {
                self.panel
                    .step(head.position, head.orientation, menu_open, seconds);
            }
            let mut pointed = [None; 2];
            let mut pulled = [false; 2];
            for hand in 0..2 {
                // A bare hand points along its ray and clicks with its
                // pinch (`bare.rs`), which has its own two gaps.
                if let Some(bare) = self.bare[hand] {
                    let was = self.ui_down[hand];
                    self.ui_down[hand] = bare.pinched;
                    pulled[hand] = bare.pinched && !was;
                    pointed[hand] = self.panel.pointed(bare.from, bare.turn);
                    continue;
                }
                let Some(controller) = controllers[hand] else {
                    self.ui_down[hand] = false;
                    continue;
                };
                let was = self.ui_down[hand];
                let down = if was {
                    controller.trigger > controllers::RELEASED
                } else {
                    controller.trigger >= controllers::PRESSED
                };
                self.ui_down[hand] = down;
                pulled[hand] = down && !was;
                pointed[hand] = controller
                    .aim
                    .and_then(|aim| self.panel.pointed(aim.position, aim.orientation));
            }
            // A click that is held keeps its hand; else the hand that
            // pulls its trigger at the panel points from then on, and a
            // hand aimed elsewhere leaves it to the other.
            let hand = self.ui_press.unwrap_or_else(|| {
                if let Some(hand) = (0..2).find(|&hand| pulled[hand] && pointed[hand].is_some()) {
                    self.ui_hand = hand;
                }
                if pointed[self.ui_hand].is_some() {
                    self.ui_hand
                } else {
                    1 - self.ui_hand
                }
            });
            self.pointing = pointed[hand].map(|pointing| (hand, pointing));
            if let Some(held) = self.ui_press
                && !self.ui_down[held]
            {
                clicks.push(false);
                self.ui_press = None;
            }
            if self.ui_press.is_none()
                && pulled[hand]
                && self.pointing.is_some()
                && (menu_open || on_control)
            {
                clicks.push(true);
                self.ui_press = Some(hand);
                if menu_open && self.bare[hand].is_some() {
                    self.guides.did(Guide::Click);
                }
                if let Some((_, pointing)) = &self.pointing {
                    log::debug!(
                        "VR pointer: a click at {:.0}, {:.0} of the screen UI",
                        pointing.pixel[0],
                        pointing.pixel[1]
                    );
                }
                self.pulse(hand, 0.02, 0.4);
            }
            self.ui_shown = menu_open || on_control || self.ui_press.is_some();
            let scroll = match self.bare[hand] {
                Some(_) => self.pinch_scroll(hand, menu_open),
                None => {
                    self.pinch_drag = panel::PinchDrag::default();
                    controllers[hand]
                        .filter(|_| menu_open && self.pointing.is_some())
                        .map_or(0.0, |controller| {
                            panel::scrolled(controller.stick[1], seconds)
                        })
                }
            };
            UiInput {
                pointer: self.pointing.map(|(_, pointing)| pointing.pixel),
                clicks,
                scroll,
            }
        }

        /// How far a bare `hand`'s pinch held on the open menu scrolls it
        /// this frame (`panel::PinchDrag`).
        fn pinch_scroll(&mut self, hand: usize, menu_open: bool) -> f32 {
            let pixel = self
                .pointing
                .filter(|(pointing_hand, _)| *pointing_hand == hand)
                .map(|(_, pointing)| pointing.pixel);
            self.pinch_drag.step(pixel, self.ui_down[hand], menu_open)
        }

        /// The camera whose picture the screen UI's panel is while the
        /// wearer's body is `standing`: UI placed over things in the
        /// world (a name over a character) is laid out from it.
        pub fn ui_camera(&self, standing: Option<Standing>) -> Option<Camera> {
            let room = self.rig?.room(
                feet(&standing?),
                self.session.floor_level(),
                self.mover.settings.seated,
            );
            let head = self.head?;
            self.panel.camera(&room, room.place(head.position))
        }

        /// Before the character controllers step, `seconds` after the
        /// last frame: the wearer's own steps walk the character that
        /// takes input and its camera turns to their gaze, the turn
        /// stick (`turn`, right positive) turns them, and the move stick
        /// (in `motion`) points a teleport or walks ([`Mover::step`]).
        pub fn walk(
            &mut self,
            motion: &mut MoveInput,
            turn: f32,
            characters: &mut Controllers,
            world: &mut World,
            assets: &Assets,
            seconds: f32,
        ) {
            if let Some(head) = self.frame.as_ref().and_then(|frame| frame.head) {
                self.head = Some(head);
            }
            let move_hand = self.mover.settings.move_hand.index();
            let landed_before = self.mover.has_landed().then_some(());
            let sticks = self.bare_sticks(move_hand, seconds);
            if let Some(stick) = sticks.moving
                && stick != [0.0, 0.0]
            {
                motion.stick = stick;
            }
            if sticks.cancel {
                self.mover.drop_teleport();
                self.guides.did(Guide::Cancel);
            }
            self.count_bare_moves(&sticks);
            let turn = turn + sticks.turning.unwrap_or(0.0);
            // A bare move hand's arc leaves its ray (held still while a
            // teleport waits to see if the hand opens flat).
            let pointer = sticks.pointer.or_else(|| {
                if let Some(bare) = self.bare[move_hand] {
                    return Some((bare.from, bare.turn));
                }
                let aim = self.frame.as_ref()?.controllers[move_hand]?.aim?;
                Some((aim.position, aim.orientation))
            });
            let tracked = self.head.map(|head| Tracked {
                head: (head.position, head.orientation),
                pointer,
                floor_level: self.session.floor_level(),
            });
            self.mover.step(
                &mut self.rig,
                tracked,
                motion,
                turn,
                characters,
                world,
                assets,
                seconds,
            );
            if let Some((seconds, strength)) = self.mover.take_buzz() {
                self.pulse(move_hand, seconds, strength);
            }
            if landed_before.is_none() && self.mover.has_landed() && self.bare[move_hand].is_some()
            {
                self.guides.did(Guide::Teleport);
            }
            self.step_guides(move_hand, seconds);
        }

        /// Counts the bare hands' walking and turning as done, once each
        /// time one starts (`guides.rs`).
        fn count_bare_moves(&mut self, sticks: &bare_moves::Sticks) {
            let settings = self.mover.settings;
            let walked = sticks.moving.is_some_and(|stick| stick != [0.0, 0.0]);
            if walked && !self.bare_walked {
                self.guides.did(Guide::Walk);
            }
            self.bare_walked = walked;
            let turned = sticks.turning.is_some_and(|turn| turn != 0.0);
            if turned && !self.bare_turned {
                self.guides.did(match settings.turn {
                    moving::TurnMode::Snap => Guide::SnapTurn,
                    moving::TurnMode::Smooth => Guide::SmoothTurn,
                });
            }
            self.bare_turned = turned;
        }

        /// Picks the hand guides for this frame (`guides.rs`).
        fn step_guides(&mut self, move_hand: usize, seconds: f32) {
            let settings = self.mover.settings;
            let seen = guides::Seen {
                bare: self.bare.map(|hand| hand.is_some()),
                pinched: self.bare.map(|hand| hand.is_some_and(|hand| hand.pinched)),
                move_hand,
                move_mode: settings.mode,
                turn_mode: settings.turn,
                menu_open: self.menu_open,
                pointing: self
                    .pointing
                    .filter(|_| self.menu_open)
                    .map(|(hand, _)| hand),
                arc_out: self.mover.pointed().is_some(),
                turned_off: !settings.hand_guides,
            };
            self.guides.step(seen, seconds);
        }

        /// What the bare hands' teleport and snap turn gestures give the
        /// sticks this frame (`bare_moves.rs`).
        fn bare_sticks(&mut self, move_hand: usize, seconds: f32) -> bare_moves::Sticks {
            // A pinch is the panel's only where the panel takes it: the
            // menu is open, or the ray is on one of the game's controls
            // (`ui_input`). The panel stands in front of the wearer even
            // with nothing on it to press, so a pinch pushed forward to
            // walk hit it and was dropped (Paul, 2026-12-24: moving
            // forward "works only part of the time").
            let panel_takes =
                |side: usize| self.ui_shown && self.pointing.is_some_and(|(hand, _)| hand == side);
            let gesturing = |side: usize| {
                self.bare[side].map(|hand| Gesturing {
                    hand,
                    on_panel: panel_takes(side),
                    flat: self.bare_flat[side],
                })
            };
            let (moving, turning) = (gesturing(move_hand), gesturing(1 - move_hand));
            let settings = self.mover.settings;
            let head = self.head.map_or(Quat::IDENTITY, |head| head.orientation);
            self.bare_moves.step(
                moving,
                turning,
                (!self.menu_open).then_some((settings.mode, settings.turn)),
                head,
                seconds,
            )
        }

        /// After the character controllers stepped, `seconds` after the
        /// last frame: the room's floor follows the ground `standing`
        /// (the character that takes input) is on.
        pub fn settle(&mut self, standing: Option<Standing>, seconds: f32) {
            if let (Some(rig), Some(standing)) = (&mut self.rig, standing) {
                rig.settle(standing.feet.y, standing.grounded, seconds);
            }
        }

        /// The wearer's head in the world while their body is
        /// `standing`: the game's camera, for scripts, sound and what's
        /// loaded around it. `None` without a character or a tracked
        /// head, when the game's own camera stands.
        pub fn head(&self, standing: Option<Standing>) -> Option<(Vec3, Quat)> {
            let room = self.rig?.room(
                feet(&standing?),
                self.session.floor_level(),
                self.mover.settings.seated,
            );
            let head = self.head?;
            Some((room.place(head.position), room.facing(head.orientation)))
        }

        /// Where the wearer's head and hands are in the world, for a
        /// game's scripts (`XRService`'s transforms): placed by their
        /// body while it is `standing`, else by the room the last frame
        /// was drawn in (scripts hold the camera, or the game has no
        /// character). A hand is the grip of the controller it holds,
        /// or a bare hand's palm; an aim is where a controller points.
        pub fn tracked(&self, standing: Option<Standing>) -> axcenity_script::XrTracked {
            let by_body = self.rig.zip(standing).map(|(rig, standing)| {
                rig.room(
                    feet(&standing),
                    self.session.floor_level(),
                    self.mover.settings.seated,
                )
            });
            let Some(room) = by_body.or(self.drawn_in) else {
                return axcenity_script::XrTracked::default();
            };
            let placed = |pose: Pose| (room.place(pose.position), room.facing(pose.orientation));
            let mut tracked = axcenity_script::XrTracked {
                head: self.head.map(placed),
                ..Default::default()
            };
            if let Some(frame) = &self.frame {
                for side in 0..2 {
                    let controller = frame.controllers[side];
                    tracked.pinches[side] = match self.bare[side] {
                        Some(hand) => hand.pinch,
                        None => controller.map_or(0.0, |controller| controller.trigger),
                    };
                    let palm = frame.hands[side].map(|hand| hand.joints[0]);
                    tracked.hands[side] = controller
                        .and_then(|controller| controller.grip)
                        .or(palm)
                        .map(placed);
                    // A bare hand's is its ray (`bare.rs`), the one it
                    // points and pinches along.
                    tracked.aims[side] = match self.bare[side] {
                        Some(hand) => Some(placed(Pose {
                            position: hand.from,
                            orientation: hand.turn,
                        })),
                        None => controller.and_then(|controller| controller.aim).map(placed),
                    };
                }
            }
            tracked
        }

        /// Buzzes the controller in `hand` for `seconds` at `strength`
        /// (0 to 1): a game's `XRService:Vibrate`.
        pub fn vibrate(&self, hand: axcenity_script::XrHand, strength: f32, seconds: f32) {
            log::debug!("VR: a script buzzes the {hand:?} hand at {strength} for {seconds} s");
            self.pulse(hand.index(), seconds, strength);
        }

        /// The hands whose pinch closed this frame, for a game's
        /// `XRService.Pinched`: a bare hand's thumb and index meeting
        /// (`bare.rs`), or a controller's trigger pulled. Not one
        /// clicking the screen UI. Call it once a frame, after
        /// [`Vr::ui_input`].
        pub fn take_pinched(&mut self) -> Vec<axcenity_script::XrHand> {
            let read = [0, 1].map(|side| match (self.bare[side], &self.frame) {
                (Some(hand), _) => bare::Pinch::Bare(hand.pinched),
                (None, Some(frame)) => frame.controllers[side]
                    .map_or(bare::Pinch::None, |controller| {
                        bare::Pinch::Trigger(controller.trigger)
                    }),
                (None, None) => bare::Pinch::None,
            });
            self.pinches
                .step(read, self.ui_press)
                .into_iter()
                .map(|side| {
                    if side == 0 {
                        axcenity_script::XrHand::Left
                    } else {
                        axcenity_script::XrHand::Right
                    }
                })
                .collect()
        }

        /// Where the built-in teleport stood the wearer's feet since the
        /// last call, for a game's `XRService.Teleported`.
        pub fn take_teleported(&mut self) -> Option<Vec3> {
            self.mover.take_landed()
        }

        /// Whether the sticks move and turn the wearer (a game's
        /// `XRService.MovementEnabled`). Off, the game moves its player
        /// itself; their own steps about the room still walk the body.
        pub fn set_movement(&mut self, on: bool) {
            self.mover.set_enabled(on);
        }

        /// Whether a loading screen covers the game this frame (the
        /// game's own, the splash, or the host's plain one). While one
        /// does, the world fades out and the panel the screen stands on
        /// is bigger, so the loading screen fills the view, as in most
        /// headset games, instead of hanging small in front of the world.
        pub fn set_covered(&mut self, covered: bool) {
            self.covered = covered;
            self.panel.set_covering(covered);
        }

        /// [`Vr::head`] as the camera scripts see: X is how far it looks
        /// up and Y its turn, in degrees; a head tilted to the side reads
        /// level.
        pub fn head_camera(&self, standing: Option<Standing>) -> Option<CameraState> {
            let (position, orientation) = self.head(standing)?;
            let forward = orientation * Vec3::NEG_Z;
            // Looking straight up or down, the top of the head says which
            // way round.
            let flat = if forward.x.hypot(forward.z) > 1e-3 {
                forward
            } else {
                orientation * (Vec3::NEG_Y * forward.y.signum())
            };
            Some(CameraState {
                position: axcenity_core::Vector3::new(position.x, position.y, position.z),
                orientation: axcenity_core::Vector3::new(
                    forward.y.clamp(-1.0, 1.0).asin().to_degrees(),
                    (-flat.x).atan2(-flat.z).to_degrees(),
                    0.0,
                ),
            })
        }

        /// Draws `list` into both eyes of the frame begun, with the
        /// wearer's hands, and ends the frame. With `standing` (the
        /// character that takes input, unless scripts hold the camera)
        /// the room is placed by that body, and `own`, its parts' draw
        /// ids, aren't drawn; without, the room is under the list's
        /// camera. A frame the headset wants nothing drawn for is ended
        /// as it is.
        pub fn draw(
            &mut self,
            renderer: &mut Renderer,
            list: &mut DrawList,
            standing: Option<Standing>,
            own: &HashSet<u64>,
        ) -> Result<()> {
            let Some(frame) = &self.frame else {
                return Ok(());
            };
            let drawing = Instant::now();
            if let Some(began) = self.began_at.take() {
                self.times.game += drawing - began;
            }
            let (Some(eyes), Some(pictures)) = (frame.eyes, frame.pictures) else {
                self.end(false);
                return Ok(());
            };
            let floor_level = self.session.floor_level();
            let room = match (self.rig, standing) {
                (Some(rig), Some(standing)) => {
                    // The next stretch under the game's camera lines up
                    // afresh.
                    self.centre = None;
                    list.items.retain(|item| !own.contains(&item.id));
                    // A teleport being pointed: its arc and marker.
                    if let Some(pointed) = self.mover.pointed() {
                        list.items.extend(pointer::pointer_items(pointed));
                    }
                    rig.room(feet(&standing), floor_level, self.mover.settings.seated)
                }
                _ => {
                    // The room is lined up with the game's camera where
                    // the head first is: the wearer starts where the game
                    // puts them, wherever in the room they stand.
                    let centre = *self.centre.get_or_insert_with(|| {
                        let head = frame.head.unwrap_or(eyes[0].pose);
                        Centre::at(head.position, head.orientation)
                    });
                    Room::under(&list.camera, centre, floor_level)
                }
            };
            for side in 0..2 {
                // A hand the headset sees is drawn as it is; one it
                // doesn't, holding a controller, is drawn holding it.
                let held = || {
                    let controller = frame.controllers[side]?;
                    let grip = controller.grip?;
                    Some(hands::held_hand(
                        side,
                        grip.position,
                        grip.orientation,
                        controller.trigger,
                        controller.squeeze,
                    ))
                };
                let joints = frame.hands[side]
                    .map(|hand| hand.joints.map(|joint| joint.position))
                    .or_else(held);
                if let Some(joints) = joints {
                    let joints = joints.map(|joint| room.place(joint));
                    list.items.extend(hands::hand_items(&joints, side));
                }
            }
            // The hand guides beside the bare hands, out of the way
            // behind a loading screen.
            if let Some(head) = frame.head.or(self.head).filter(|_| !self.covered) {
                let wrists = [0, 1].map(|side| {
                    frame.hands[side]
                        .filter(|_| self.bare[side].is_some())
                        .map(|hand| hand.joints[1].position)
                });
                list.items.extend(guides::guide_items(
                    self.guides.shown(),
                    wrists,
                    (head.position, head.orientation),
                    &room,
                ));
            }
            // The game menu's button over the turning hand's palm.
            if let Some(shown) = &self.palm_shown {
                let turn = room.facing(Quat::IDENTITY);
                list.items
                    .push(palm_menu::item(shown, |at| room.place(at), turn));
            }
            // The game's screen UI on its panel, with the pointer's dot,
            // and the start of its beam from the hand.
            let shown = self
                .pointing
                .filter(|_| self.ui_shown && !list.ui.is_empty());
            if let Some((_, pointing)) = &shown {
                list.items.extend(panel::beam_items(&room, pointing));
            }
            let dot = shown.map(|(_, pointing)| pointing.pixel);
            let screen = self.panel.in_world(&room, dot);
            let views = [room.eye(&room_eye(&eyes[0])), room.eye(&room_eye(&eyes[1]))];
            let (vignette, fade) = self.mover.shade();
            // Behind a loading screen the world is dark.
            let fade = if self.covered { 1.0 } else { fade };
            let shade = EyeShade { vignette, fade };
            self.drawn_in = Some(room);
            let drawn = renderer.render_eyes(list, &views, shade, screen.as_ref(), pictures);
            let ending = Instant::now();
            self.times.drawing += ending - drawing;
            self.end(drawn.is_ok());
            let ended = Instant::now();
            self.times.ending += ended - ending;
            self.ended_at = Some(ended);
            if drawn.is_ok() {
                self.times.frame();
                self.count();
            }
            drawn
        }

        /// Counts a frame drawn, for the log: the first one, whether the
        /// wearer has the game in front of them, and the rate now and
        /// then.
        fn count(&mut self) {
            if self.drawn == 0 {
                log::info!("the first frame is in the VR headset");
            }
            self.drawn += 1;
            let focused = self.session.focused();
            if focused != self.focused {
                self.focused = focused;
                log::info!(
                    "the VR headset {}",
                    if focused {
                        "shows the game, with its input"
                    } else {
                        "took the input away (its own menu, or the headset is off)"
                    }
                );
            }
            let (since, then) = self.counted;
            let seconds = since.elapsed();
            if seconds >= RATE_LOGGED_EVERY {
                let frames = self.drawn - then;
                log::debug!(
                    "VR: {frames} frames in {:.1} s ({:.1} a second); {}",
                    seconds.as_secs_f32(),
                    frames as f32 / seconds.as_secs_f32(),
                    self.times.summary()
                );
                self.times.restart();
                self.counted = (Instant::now(), self.drawn);
            }
        }

        /// Ends the frame begun, if one is: `drawn` says its eyes were
        /// drawn.
        fn end(&mut self, drawn: bool) {
            if let Some(frame) = self.frame.take()
                && let Err(err) = self.session.end_frame(frame, drawn)
            {
                log::warn!("the VR headset didn't take a frame: {err}");
            }
        }

        /// Closes the session: `renderer` lets go of the headset's
        /// pictures first, as they go with it.
        pub fn close(mut self, renderer: Option<&mut Renderer>) {
            self.end(false);
            self.session.request_exit();
            if let Some(renderer) = renderer {
                renderer.forget_eye_pictures();
            }
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
mod headset {
    use std::path::PathBuf;

    use std::collections::HashSet;

    use anyhow::Result;
    use axcenity_assets::Assets;
    use axcenity_character::{Controllers, MoveInput, Standing};
    use axcenity_core::World;
    use axcenity_core::input::InputEvent;
    use axcenity_render::glam::{Quat, Vec3};
    use axcenity_render::{Camera, Capabilities, DrawList, GraphicsSettings, Renderer};

    use super::{Mirror, UiInput};

    pub enum Step {
        Frame,
        Idle,
        Ended,
    }

    /// Never made on this system: `start` always fails.
    pub enum Vr {}

    pub fn start(
        _mirror: Option<(Mirror, (u32, u32))>,
        _title: &str,
        _settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<(Renderer, Vr)> {
        anyhow::bail!("VR headsets are played on Windows and Linux for now")
    }

    pub fn start_if(
        _mirror: Option<(Mirror, (u32, u32))>,
        _title: &str,
        _settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
        _wanted: impl FnOnce() -> bool,
    ) -> Result<(Renderer, Vr)> {
        anyhow::bail!("VR headsets are played on Windows and Linux for now")
    }

    pub fn adopt_installed_runtime() -> Option<PathBuf> {
        None
    }

    impl Vr {
        pub fn begin(&mut self) -> Result<Step> {
            match *self {}
        }

        pub fn input_events(&mut self) -> Vec<InputEvent> {
            match *self {}
        }

        pub fn keep_settings_in(&mut self, _: Option<PathBuf>) {
            match *self {}
        }

        pub fn settings(&self) -> axcenity_script::XrSettings {
            match *self {}
        }

        pub fn set_settings(&mut self, _: axcenity_script::XrSettings) {
            match *self {}
        }

        pub fn screen(&self) -> (u32, u32) {
            match *self {}
        }

        pub fn ui_input(&mut self, _: bool, _: bool) -> UiInput {
            match *self {}
        }

        pub fn ui_camera(&self, _: Option<Standing>) -> Option<Camera> {
            match *self {}
        }

        #[allow(clippy::too_many_arguments)]
        pub fn walk(
            &mut self,
            _: &mut MoveInput,
            _: f32,
            _: &mut Controllers,
            _: &mut World,
            _: &Assets,
            _: f32,
        ) {
            match *self {}
        }

        pub fn settle(&mut self, _: Option<Standing>, _: f32) {
            match *self {}
        }

        pub fn head(&self, _: Option<Standing>) -> Option<(Vec3, Quat)> {
            match *self {}
        }

        pub fn tracked(&self, _: Option<Standing>) -> axcenity_script::XrTracked {
            match *self {}
        }

        pub fn vibrate(&self, _: axcenity_script::XrHand, _: f32, _: f32) {
            match *self {}
        }

        pub fn take_teleported(&mut self) -> Option<Vec3> {
            match *self {}
        }

        pub fn take_pinched(&mut self) -> Vec<axcenity_script::XrHand> {
            match *self {}
        }

        pub fn set_movement(&mut self, _: bool) {
            match *self {}
        }

        pub fn set_covered(&mut self, _: bool) {
            match *self {}
        }

        pub fn head_camera(&self, _: Option<Standing>) -> Option<axcenity_script::CameraState> {
            match *self {}
        }

        pub fn draw(
            &mut self,
            _: &mut Renderer,
            _: &mut DrawList,
            _: Option<Standing>,
            _: &HashSet<u64>,
        ) -> Result<()> {
            match *self {}
        }

        pub fn close(self, _: Option<&mut Renderer>) {
            match self {}
        }
    }
}

pub use headset::{Step, Vr, adopt_installed_runtime, start, start_if};

/// Whether this system has headsets to play in (`start` can succeed).
pub const HEADSETS_HERE: bool = cfg!(any(target_os = "linux", target_os = "windows"));

/// A window for the copy of the left eye: what a renderer can draw to.
pub type Mirror = axcenity_render::wgpu::SurfaceTarget<'static>;

#[cfg(test)]
mod tests {
    use super::*;

    fn eye(position: Vec3, orientation: Quat) -> RoomEye {
        RoomEye {
            position,
            orientation,
            left: -0.8,
            right: 0.7,
            up: 0.75,
            down: -0.85,
        }
    }

    fn near(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    /// A game camera at `position` looking along `forward`.
    fn camera(position: Vec3, forward: Vec3) -> Camera {
        Camera {
            position,
            look_at: position + forward,
            fov_y_degrees: 70.0,
        }
    }

    #[test]
    fn a_heading_grows_to_the_left_from_minus_z() {
        assert!(heading(Vec3::NEG_Z).unwrap().abs() < 1e-6);
        let left = heading(Vec3::NEG_X).unwrap();
        assert!((left - std::f32::consts::FRAC_PI_2).abs() < 1e-6, "{left}");
        assert_eq!(heading(Vec3::Y), None);
        // The heading turns -Z onto the direction it came from.
        let turned = Quat::from_rotation_y(left) * Vec3::NEG_Z;
        assert!(near(turned, Vec3::NEG_X), "{turned}");
    }

    #[test]
    fn the_head_starts_at_the_games_camera_facing_its_way() {
        // The wearer stands 1 m right of and 2 m behind the room's
        // middle, eyes 1.63 m up, facing the room's -X.
        let facing = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let head = Vec3::new(1.0, EYE_HEIGHT, 2.0);
        let centre = Centre::at(head, facing);
        // The game's camera looks down the world's +X.
        let game = camera(Vec3::new(10.0, 20.0, 30.0), Vec3::X);
        let room = Room::under(&game, centre, true);
        let seen = room.eye(&eye(head, facing));
        assert!(near(seen.position, game.position), "{}", seen.position);
        assert!(near(seen.orientation * Vec3::NEG_Z, Vec3::X));
        assert!(near(seen.orientation * Vec3::Y, Vec3::Y));
        assert_eq!((seen.left, seen.down), (-0.8, -0.85));
    }

    #[test]
    fn a_step_in_the_room_is_a_step_in_the_world_at_the_worlds_scale() {
        let centre = Centre::at(Vec3::new(0.0, EYE_HEIGHT, 0.0), Quat::IDENTITY);
        // Both the head and the game's camera look down -Z: no turn.
        let game = camera(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Z);
        let room = Room::under(&game, centre, true);
        // One metre forward and crouched 0.5 m.
        let moved = room.eye(&eye(Vec3::new(0.0, EYE_HEIGHT - 0.5, -1.0), Quat::IDENTITY));
        let expected = game.position + Vec3::new(0.0, -0.5, -1.0) * UNITS_PER_METRE;
        assert!(near(moved.position, expected), "{}", moved.position);
        // Turned to face the world's +X, the same step goes down +X.
        let game = camera(Vec3::new(0.0, 10.0, 0.0), Vec3::X);
        let room = Room::under(&game, centre, true);
        let moved = room.eye(&eye(Vec3::new(0.0, EYE_HEIGHT, -1.0), Quat::IDENTITY));
        let expected = game.position + Vec3::X * UNITS_PER_METRE;
        assert!(near(moved.position, expected), "{}", moved.position);
    }

    #[test]
    fn two_eyes_are_their_real_distance_apart_in_units() {
        let centre = Centre::at(Vec3::new(0.0, EYE_HEIGHT, 0.0), Quat::IDENTITY);
        let room = Room::under(&camera(Vec3::ZERO, Vec3::NEG_Z), centre, true);
        let left = room.eye(&eye(Vec3::new(-0.032, EYE_HEIGHT, 0.0), Quat::IDENTITY));
        let right = room.eye(&eye(Vec3::new(0.032, EYE_HEIGHT, 0.0), Quat::IDENTITY));
        let apart = (right.position - left.position).length();
        assert!((apart - 0.064 * UNITS_PER_METRE).abs() < 1e-4, "{apart}");
    }

    #[test]
    fn heights_from_where_the_head_started_stand_on_the_ground_too() {
        // No floor known: the headset's heights start at 0 at the head.
        let centre = Centre::at(Vec3::ZERO, Quat::IDENTITY);
        let game = camera(Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Z);
        let room = Room::under(&game, centre, false);
        let seen = room.eye(&eye(Vec3::ZERO, Quat::IDENTITY));
        assert!(near(seen.position, game.position), "{}", seen.position);
    }

    /// A GPU device for picture tests, or `None` on machines without one.
    pub(crate) fn test_gpu() -> Option<(axcenity_render::wgpu::Device, axcenity_render::wgpu::Queue)>
    {
        let instance = axcenity_render::adapters::instance();
        let adapter =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None)).ok()?;
        pollster::block_on(adapter.request_device(&Default::default())).ok()
    }

    /// Writes RGBA `pixels` as a PNG, for a test that keeps its picture.
    pub(crate) fn write_png(path: &std::path::Path, pixels: &[u8], (width, height): (u32, u32)) {
        let file = axcenity_platform::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(pixels)
            .unwrap();
    }
}
