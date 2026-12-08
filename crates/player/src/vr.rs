//! Playing in a VR headset (`--vr`; VR play, VR1, VR3 and VR4): the
//! headset's session, where its eyes and the wearer's hands are in the
//! game's world each frame, and its controllers as the game's gamepad.
//!
//! The headset is reached through the system's OpenXR runtime (WiVRn,
//! SteamVR, Meta Quest Link), found at run time, on Windows and Linux.
//! `axcenity_xr`'s play session owns the frame timing and the eyes;
//! `axcenity_render` opens the graphics device the runtime asks for and
//! draws each eye; this module joins them and places the room in the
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
//! what the teleport hand points at is drawn by `pointer.rs`
//! (`docs/research/vr-play/README.md`).

// Only Windows and Linux have a headset to drive; elsewhere the pieces below
// are built for their tests and nothing calls them.
#![cfg_attr(not(any(target_os = "linux", target_os = "windows")), allow(dead_code))]

use axcenity_render::glam::{Quat, Vec3};
use axcenity_render::{Camera, EyeView};

mod controllers;
mod hands;
mod moving;
mod pointer;
mod rig;

/// Units per metre: the 1.75 m default humanoid is 5 units tall.
pub(crate) const UNITS_PER_METRE: f32 = axcenity_project::STUDS_PER_METRE;

/// How high a standing wearer's eyes are taken to be above the ground the
/// game's camera stands for, in metres: the default humanoid's.
pub(crate) const EYE_HEIGHT: f32 = 1.63;

/// One eye as the headset tracks it: in the room (metres, +Y up), with
/// its picture's edges as angles in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RoomEye {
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
pub(crate) struct Centre {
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
    pub(crate) fn at(position: Vec3, orientation: Quat) -> Self {
        Self {
            floor: Vec3::new(position.x, 0.0, position.z),
            yaw: heading(orientation * Vec3::NEG_Z).unwrap_or(0.0),
        }
    }
}

/// The room in the world: where a spot of its floor is, how it's turned,
/// and whether the headset's heights are above the floor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Room {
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
    pub(crate) fn under(camera: &Camera, centre: Centre, floor_level: bool) -> Self {
        let yaw = heading(camera.look_at - camera.position).unwrap_or(0.0);
        Self {
            ground: camera.position - Vec3::Y * (EYE_HEIGHT * UNITS_PER_METRE),
            turn: Quat::from_rotation_y(yaw - centre.yaw),
            floor: centre.floor,
            lift: if floor_level { 0.0 } else { EYE_HEIGHT },
        }
    }

    /// A point of the room (metres) in the world (units).
    pub(crate) fn place(&self, position: Vec3) -> Vec3 {
        let from_floor = position - self.floor + Vec3::Y * self.lift;
        self.ground + self.turn * (from_floor * UNITS_PER_METRE)
    }

    /// A turn in the room, in the world.
    pub(crate) fn facing(&self, orientation: Quat) -> Quat {
        self.turn * orientation
    }

    /// `eye` in the world, for the renderer.
    pub(crate) fn eye(&self, eye: &RoomEye) -> EyeView {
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

#[cfg(any(target_os = "linux", target_os = "windows"))]
mod headset {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use std::collections::HashSet;

    use anyhow::{Context, Result};
    use axcenity_assets::Assets;
    use axcenity_character::{Controllers, MoveInput, Standing};
    use axcenity_core::World;
    use axcenity_core::input::{InputEvent, InputKind};
    use axcenity_render::glam::{Quat, Vec3};
    use axcenity_render::{Capabilities, DrawList, EyeShade, GraphicsSettings, Renderer};
    use axcenity_xr::openxr::{PlayEye, PlayFrame, PlayHeadset, PlaySession, PlayStep};
    use axcenity_xr::{HandSide, Pose};
    use winit::window::Window;

    use super::controllers::{self, Held, Pad};
    use super::moving::{Hand, MoveMode, Mover, Settings, Tracked};
    use super::rig::Rig;
    use super::{Centre, Room, RoomEye, hands, pointer};

    /// What a frame in the headset comes to.
    pub(crate) enum Step {
        /// The runtime waited for this frame and it is begun: run the
        /// game's steps, then [`Vr::draw`].
        Frame,
        /// The headset isn't showing the game: nothing paces the frame.
        Idle,
        /// The wearer quit from the headset, or its runtime closed.
        Ended,
    }

    /// A game being played in a headset.
    pub(crate) struct Vr {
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
        /// How the wearer moves: teleport or smooth, turning, comfort
        /// (`moving.rs`).
        mover: Mover,
        /// Where their movement settings are kept (`vr.json`).
        folder: Option<PathBuf>,
        /// How long both sticks have been held clicked in, in seconds:
        /// long enough changes between Teleport and Smooth. Negative once
        /// it has, until they're let go.
        both_clicked: f32,
        /// Frames drawn into the headset, and since when they're counted
        /// for the log.
        drawn: u64,
        counted: (Instant, u64),
        /// Whether the game had the headset's focus at the last frame.
        focused: bool,
    }

    /// How often the log says how fast frames reach the headset
    /// (`RUST_LOG=axcenity_player::vr=debug`).
    const RATE_LOGGED_EVERY: Duration = Duration::from_secs(5);

    /// Both sticks held clicked in this long, in seconds, change between
    /// Teleport and Smooth: the way to try both from inside the headset
    /// until the game menu has its VR page (VR6).
    const BOTH_CLICKED: f32 = 0.6;

    /// Finds the headset, opens the graphics device its runtime asks for
    /// and makes a renderer and a session on it, the window showing a
    /// copy of the left eye. Blocks until the headset is there (WiVRn),
    /// then as long as any renderer's start: call it off the window's
    /// thread.
    pub(crate) fn start(
        window: Arc<Window>,
        title: &str,
        settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<(Renderer, Vr)> {
        let headset = PlayHeadset::open(title)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .context("--vr: no VR headset to play in")?;
        let eye_size = headset.eye_size();
        log::info!(
            "VR headset: {} through {}, {} x {} pixels an eye",
            headset.name(),
            headset.runtime(),
            eye_size.0,
            eye_size.1
        );
        let size = window.inner_size();
        let (mut renderer, link) = Renderer::on_headset(
            window,
            (size.width, size.height),
            headset.instance(),
            headset.system(),
            eye_size,
            settings,
        )
        .context("--vr: the headset's graphics couldn't be set up")?;
        let mut session = headset
            .start(
                link.session,
                link.waiter,
                link.stream,
                link.format,
                eye_size,
            )
            .map_err(|err| anyhow::anyhow!("{err}"))
            .context("--vr: the headset's session couldn't start")?;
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
                mover: Mover::default(),
                folder: None,
                both_clicked: 0.0,
                drawn: 0,
                counted: (Instant::now(), 0),
                focused: false,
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
        pub(crate) fn begin(&mut self) -> Result<Step> {
            // A frame left open by an error is closed, showing nothing.
            self.end(false);
            let step = self
                .session
                .begin_frame()
                .map_err(|err| anyhow::anyhow!("the VR headset stopped answering: {err}"))?;
            Ok(match step {
                PlayStep::Frame(frame) => {
                    self.frame = Some(*frame);
                    Step::Frame
                }
                PlayStep::Idle => Step::Idle,
                PlayStep::Ended => Step::Ended,
            })
        }

        /// What the controllers did since the last frame, as a gamepad's
        /// events for the game's input (`controllers.rs`). Without a
        /// frame begun (the headset is off, or its menu has the input)
        /// everything they held is let go.
        pub(crate) fn input_events(&mut self) -> Vec<InputEvent> {
            let controllers = match &self.frame {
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
        pub(crate) fn keep_settings_in(&mut self, folder: Option<PathBuf>) {
            let settings = Settings::load(folder.as_deref());
            log::info!(
                "VR movement: {:?}, {:?} turns, the {:?} hand moves",
                settings.mode,
                settings.turn,
                settings.move_hand
            );
            self.mover = Mover::new(settings);
            self.folder = folder;
        }

        /// Both sticks held clicked in change between Teleport and
        /// Smooth, with a buzz in both hands, and the choice is kept.
        fn switch_on_both_clicks(&mut self, seconds: f32) {
            let both = self.frame.as_ref().is_some_and(|frame| {
                frame.controllers.iter().all(|controller| {
                    controller.is_some_and(|controller| {
                        controller.buttons & controllers::bits::STICK != 0
                    })
                })
            });
            if !both {
                self.both_clicked = 0.0;
                return;
            }
            if self.both_clicked < 0.0 {
                return;
            }
            self.both_clicked += seconds.max(0.0);
            if self.both_clicked >= BOTH_CLICKED {
                self.both_clicked = -1.0;
                let mode = self.mover.switch_mode();
                log::info!(
                    "VR movement: {}",
                    match mode {
                        MoveMode::Teleport => "Teleport",
                        MoveMode::Smooth => "Smooth",
                    }
                );
                self.mover.settings.save(self.folder.as_deref());
                self.pulse(0, 0.08, 0.6);
                self.pulse(1, 0.08, 0.6);
            }
        }

        /// Before the character controllers step, `seconds` after the
        /// last frame: the wearer's own steps walk the character that
        /// takes input and its camera turns to their gaze, the turn
        /// stick (`turn`, right positive) turns them, and the move stick
        /// (in `motion`) points a teleport or walks ([`Mover::step`]).
        pub(crate) fn walk(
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
            self.switch_on_both_clicks(seconds);
            let move_hand = self.mover.settings.move_hand.index();
            let pointer = self.frame.as_ref().and_then(|frame| {
                let aim = frame.controllers[move_hand]?.aim?;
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
        }

        /// After the character controllers stepped, `seconds` after the
        /// last frame: the room's floor follows the ground `standing`
        /// (the character that takes input) is on.
        pub(crate) fn settle(&mut self, standing: Option<Standing>, seconds: f32) {
            if let (Some(rig), Some(standing)) = (&mut self.rig, standing) {
                rig.settle(standing.feet.y, standing.grounded, seconds);
            }
        }

        /// The wearer's head in the world while their body is
        /// `standing`: the game's camera, for scripts, sound and what's
        /// loaded around it. `None` without a character or a tracked
        /// head, when the game's own camera stands.
        pub(crate) fn head(&self, standing: Option<Standing>) -> Option<(Vec3, Quat)> {
            let room = self.rig?.room(
                feet(&standing?),
                self.session.floor_level(),
                self.mover.settings.seated,
            );
            let head = self.head?;
            Some((room.place(head.position), room.facing(head.orientation)))
        }

        /// Draws `list` into both eyes of the frame begun, with the
        /// wearer's hands, and ends the frame. With `standing` (the
        /// character that takes input, unless scripts hold the camera)
        /// the room is placed by that body, and `own`, its parts' draw
        /// ids, aren't drawn; without, the room is under the list's
        /// camera. A frame the headset wants nothing drawn for is ended
        /// as it is.
        pub(crate) fn draw(
            &mut self,
            renderer: &mut Renderer,
            list: &mut DrawList,
            standing: Option<Standing>,
            own: &HashSet<u64>,
        ) -> Result<()> {
            let Some(frame) = &self.frame else {
                return Ok(());
            };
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
            let views = [room.eye(&room_eye(&eyes[0])), room.eye(&room_eye(&eyes[1]))];
            let (vignette, fade) = self.mover.shade();
            let shade = EyeShade { vignette, fade };
            let drawn = renderer.render_eyes(list, &views, shade, pictures);
            self.end(drawn.is_ok());
            if drawn.is_ok() {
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
                    "VR: {frames} frames in {:.1} s ({:.1} a second)",
                    seconds.as_secs_f32(),
                    frames as f32 / seconds.as_secs_f32()
                );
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
        pub(crate) fn close(mut self, renderer: Option<&mut Renderer>) {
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
    use std::sync::Arc;

    use std::collections::HashSet;

    use anyhow::Result;
    use axcenity_assets::Assets;
    use axcenity_character::{Controllers, MoveInput, Standing};
    use axcenity_core::World;
    use axcenity_core::input::InputEvent;
    use axcenity_render::glam::{Quat, Vec3};
    use axcenity_render::{Capabilities, DrawList, GraphicsSettings, Renderer};
    use winit::window::Window;

    pub(crate) enum Step {
        Frame,
        Idle,
        Ended,
    }

    /// Never made on this system: `start` always fails.
    pub(crate) enum Vr {}

    pub(crate) fn start(
        _window: Arc<Window>,
        _title: &str,
        _settings: impl FnOnce(&Capabilities) -> GraphicsSettings,
    ) -> Result<(Renderer, Vr)> {
        anyhow::bail!("--vr: VR headsets are played on Windows and Linux for now")
    }

    impl Vr {
        pub(crate) fn begin(&mut self) -> Result<Step> {
            match *self {}
        }

        pub(crate) fn input_events(&mut self) -> Vec<InputEvent> {
            match *self {}
        }

        pub(crate) fn keep_settings_in(&mut self, _: Option<PathBuf>) {
            match *self {}
        }

        #[allow(clippy::too_many_arguments)]
        pub(crate) fn walk(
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

        pub(crate) fn settle(&mut self, _: Option<Standing>, _: f32) {
            match *self {}
        }

        pub(crate) fn head(&self, _: Option<Standing>) -> Option<(Vec3, Quat)> {
            match *self {}
        }

        pub(crate) fn draw(
            &mut self,
            _: &mut Renderer,
            _: &mut DrawList,
            _: Option<Standing>,
            _: &HashSet<u64>,
        ) -> Result<()> {
            match *self {}
        }

        pub(crate) fn close(self, _: Option<&mut Renderer>) {
            match self {}
        }
    }
}

pub(crate) use headset::{Step, Vr, start};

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
}
