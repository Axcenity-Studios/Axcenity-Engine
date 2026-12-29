//! Play in a VR headset (Play ▸ VR Headset; VR play, VR7;
//! `docs/architecture/play-mode.md`, Play in a VR headset).
//!
//! It is the editor's own Play, in this process: the same session on a
//! copy of the world, so Stop, Properties, the Explorer and breakpoints
//! work as ever (`play/headset.rs`). What differs is where it is drawn and
//! what paces it. The headset's runtime picks the graphics device its
//! pictures are made on, and the editor's was made long before, so the
//! headset gets a device and a scene renderer of its own for as long as
//! the game is in it ([`HeadsetGame`]); the Scene View shows a copy of
//! the left eye, read back from there. And the headset's frames pace the
//! game's: each waits for the headset, not for the monitor, and the
//! editor's window is redrawn between them only so often
//! ([`EDITOR_EVERY`]). While that window is hidden the game plays on
//! ([`EditorApp::headset_frames_unseen`]): someone wearing a headset
//! isn't looking at it.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use axcenity_render::Renderer;
use axcenity_vr_play::{Step, UiInput, Vr};
use eframe::egui;
use eframe::egui_wgpu::RenderState;

use super::EditorApp;
use crate::play::multi::PlayView;
use crate::play::window::PlayWindow;
use crate::theme::{self, filled_icons, icons};
use crate::viewport::{HeadsetScene, PlayCamera};
use crate::widgets::{self, Role, Tip};

/// How long the headset's frames run on before the editor's own window is
/// redrawn: presenting to a monitor can wait for it, and a headset shows
/// more frames a second than most monitors. A redraw every 18 ms at most
/// keeps Properties, the Explorer and the mirror live.
const EDITOR_EVERY: Duration = Duration::from_millis(18);

/// How long the headset's frames run on in one go while the editor's
/// window is hidden: the windowing layer rests for a moment after each
/// go, and a headset frame is missed with each rest.
const HIDDEN_FOR: Duration = Duration::from_millis(250);

/// How often the Scene View's copy of the left eye is asked for.
const MIRROR_EVERY: Duration = Duration::from_millis(50);

/// The widest the Scene View's copy is drawn, in pixels: it is read back
/// from the headset's graphics device and sent to the editor's.
const MIRROR_WIDEST: f32 = 960.0;

/// How often the editor looks whether the headset has answered, while it
/// waits for one.
const WAITING_LOOKS: Duration = Duration::from_millis(100);

/// What the look for a headset answers with: the headset and the scene
/// renderer on its graphics device, or why there is none.
type Made = anyhow::Result<(Renderer, Vr)>;

/// A headset being looked for, on a thread: its runtime can take its time
/// (WiVRn answers once the headset has joined it).
pub(super) struct HeadsetStart {
    /// Kept only by tests, which answer for the headset themselves
    /// (`look_for_headset`).
    #[cfg_attr(not(test), allow(dead_code))]
    answers: Option<mpsc::Sender<Made>>,
    made: mpsc::Receiver<Made>,
    since: Instant,
    /// Still wanted: Cancel and Stop only say so here, as the thread
    /// can't be stopped, and what it finds is then let go.
    wanted: bool,
}

/// The headset a game is being played in.
pub(super) struct HeadsetGame {
    vr: Vr,
    /// The scene's renderer on the headset's graphics device.
    renderer: Renderer,
    /// The frame the headset began this pass and the pointer its wearer's
    /// hands gave the screen UI, until it's drawn. `None` when the headset
    /// isn't showing the game.
    began: Option<UiInput>,
    /// The device whose scripts were told they're played in a headset.
    told: Option<PlayView>,
    mirror: MirrorView,
    rate: Rate,
}

/// The Scene View's copy of the left eye.
#[derive(Default)]
struct MirrorView {
    texture: Option<egui::TextureHandle>,
    /// The size to ask for, in pixels: the Scene View's shape.
    size: (u32, u32),
    asked: Option<Instant>,
    /// When the Scene View last showed it: nothing is copied for a pane
    /// nobody sees.
    seen: Option<Instant>,
}

/// How fast frames reach the headset, for the Scene View's status.
struct Rate {
    since: Instant,
    frames: u32,
    /// Frames a second over the last second counted; `None` before one.
    last: Option<f32>,
    /// Whether the last frame was shown in the headset.
    showing: bool,
}

impl Rate {
    fn new() -> Self {
        Self {
            since: Instant::now(),
            frames: 0,
            last: None,
            showing: false,
        }
    }

    fn count(&mut self, shown: bool) {
        self.showing = shown;
        if shown {
            self.frames += 1;
        }
        let seconds = self.since.elapsed().as_secs_f32();
        if seconds >= 1.0 {
            self.last = Some(self.frames as f32 / seconds);
            self.frames = 0;
            self.since = Instant::now();
        }
    }
}

/// What the headset made of this pass of the editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeadsetPass {
    /// No game is played in a headset.
    Out,
    /// The headset waited for its next frame and began it.
    Frame,
    /// The headset isn't showing the game (not worn, or its own menu is
    /// up): the game steps, undrawn.
    Idle,
}

impl HeadsetGame {
    /// The size the game's screen UI is laid out for: the headset's panel.
    pub(super) fn screen(&self) -> (u32, u32) {
        self.vr.screen()
    }

    pub(super) fn vr(&mut self) -> &mut Vr {
        &mut self.vr
    }
}

impl EditorApp {
    /// Whether the game is being played in a headset now.
    pub(super) fn in_headset(&self) -> bool {
        self.headset.is_some() && self.playing()
    }

    /// Whether Play is waiting for a headset to answer.
    pub(super) fn headset_waited_for(&self) -> bool {
        self.headset_start
            .as_ref()
            .is_some_and(|start| start.wanted)
    }

    /// Whether the Scene View shows the headset's pane: the wait for it,
    /// or what its wearer sees.
    pub(super) fn headset_shown(&self) -> bool {
        self.in_headset() || self.headset_waited_for()
    }

    /// Looks for the headset, for Play to start in it or for the game
    /// playing to move there. The Mocap view lets go of its own session
    /// first: a program holds one.
    pub(super) fn connect_headset(&mut self) {
        if self.headset.is_some() {
            return;
        }
        if let Some(start) = &mut self.headset_start {
            // The earlier look is still on its way.
            start.wanted = true;
            return;
        }
        if !PlayWindow::Headset.offered() {
            self.output
                .error("VR headsets are played on Windows and Linux for now.");
            return;
        }
        if self.animation.lend_headset() {
            self.output.info(
                "The Animation tab's Mocap view let go of the headset, for the game to be \
                 played in it.",
            );
        }
        let title = self
            .project
            .as_ref()
            .map_or("Axcenity", |project| project.name.as_str())
            .to_owned();
        let graphics = self.play_graphics.clone().unwrap_or(self.graphics.clone());
        match look_for_headset(title, graphics) {
            Ok((made, answers)) => {
                self.output.info(
                    "Looking for the VR headset. Play starts in it when it answers: start its \
                     link on this computer (SteamVR, WiVRn, the Quest's Link) and put it on.",
                );
                self.headset_start = Some(HeadsetStart {
                    made,
                    answers,
                    since: Instant::now(),
                    wanted: true,
                });
            }
            Err(err) => {
                self.animation.headset_returned();
                self.output
                    .error(format!("Couldn't start looking for the VR headset: {err}"));
            }
        }
    }

    /// Stops waiting for the headset. The look for it can't be stopped:
    /// what it finds is let go when it answers.
    pub(super) fn cancel_headset(&mut self) {
        if let Some(start) = &mut self.headset_start
            && std::mem::take(&mut start.wanted)
        {
            self.output.info("Stopped waiting for the VR headset.");
        }
    }

    /// Takes the headset once the look for it has answered: Play starts
    /// in it, or the game playing moves there.
    pub(super) fn headset_poll(&mut self, ctx: &egui::Context, render_state: Option<&RenderState>) {
        // A game that ended some other way than Stop.
        if self.headset.is_some() && !self.playing() {
            self.close_headset();
        }
        // The Scene View draws no scene while it shows the wait or the
        // headset's mirror, and the headset's renderer holds the scene
        // on the GPU as well: the Scene View's own is let go meanwhile,
        // so the scene isn't in video memory twice. It is made again
        // when the Scene View next draws.
        if let Some(render_state) = render_state {
            if self.headset_shown() {
                self.viewport.release_renderer(render_state);
                self.headset_took_renderer = true;
            } else if std::mem::take(&mut self.headset_took_renderer) {
                self.viewport
                    .make_renderer_in_background(render_state, &self.graphics);
            }
        }
        let Some(start) = &self.headset_start else {
            return;
        };
        let made = match start.made.try_recv() {
            Ok(made) => made,
            Err(mpsc::TryRecvError::Empty) => {
                if start.wanted {
                    ctx.request_repaint_after(WAITING_LOOKS);
                }
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => Err(anyhow::anyhow!(
                "the look for it stopped before it finished"
            )),
        };
        let wanted = start.wanted;
        self.headset_start = None;
        let (mut renderer, vr) = match made {
            Ok(made) => made,
            Err(err) => {
                self.animation.headset_returned();
                if wanted {
                    self.output.error(format!(
                        "Play in the VR headset didn't start: {err:#}. Is its link running on \
                         this computer (SteamVR, WiVRn, the Quest's Link)? Play › Scene View \
                         plays without it."
                    ));
                }
                return;
            }
        };
        if !wanted || self.running() {
            vr.close(Some(&mut renderer));
            self.animation.headset_returned();
            return;
        }
        self.headset = Some(Box::new(HeadsetGame {
            vr,
            renderer,
            began: None,
            told: None,
            mirror: MirrorView::default(),
            rate: Rate::new(),
        }));
        if !self.playing() {
            self.play();
        }
        if !self.playing() {
            // Play didn't start (the project couldn't be saved, say).
            self.close_headset();
            return;
        }
        // The game's scripts hear of it with the headset's first frame
        // (`headset_begin`), and the wearer's movement settings are the
        // ones the built game keeps for them.
        let folder = self
            .project
            .as_ref()
            .and_then(|project| super::session::play_save_folder(&project.name));
        if let Some(headset) = &mut self.headset {
            headset.vr.keep_settings_in(folder);
        }
        self.viewport.clear_headset();
        self.game_keys = crate::play::GameKeys::default();
        self.last_frame = None;
        self.output.info(
            "Playing in the VR headset. Stop (Shift+F5) here, or quitting from the headset, \
             ends it.",
        );
        ctx.request_repaint();
    }

    /// Lets go of the headset: the game playing stays, in the Scene View.
    pub(super) fn close_headset(&mut self) {
        let Some(headset) = self.headset.take() else {
            return;
        };
        if let Some(play) = &mut self.play {
            play.set_headset(headset.vr.settings(), false);
        }
        // The session ends before its renderer goes.
        let HeadsetGame {
            vr, mut renderer, ..
        } = *headset;
        vr.close(Some(&mut renderer));
        drop(renderer);
        self.viewport.clear_headset();
        self.headset_pads.clear();
        self.animation.headset_returned();
        self.last_frame = None;
    }

    /// The start of a pass while a game is played in the headset: waits
    /// for the headset's next frame and begins it, and reads its wearer's
    /// controllers (the game's gamepad) and their pointer on the screen
    /// UI. The headset ending the session (its wearer quit, or its link
    /// closed) stops the game.
    pub(super) fn headset_begin(&mut self) -> HeadsetPass {
        if !self.in_headset() {
            return HeadsetPass::Out;
        }
        let menu_open = self.play.as_ref().is_some_and(|play| play.menu_open());
        let on_control = self.viewport.headset_on_control();
        let view = self.play.as_ref().map(|play| play.view());
        let Some(headset) = &mut self.headset else {
            return HeadsetPass::Out;
        };
        // The device shown is the one whose player wears the headset.
        if headset.told != view
            && let Some(play) = &mut self.play
        {
            play.set_headset(headset.vr.settings(), true);
            headset.told = view;
        }
        let began = headset.vr.begin();
        let ui = headset.vr.ui_input(menu_open, on_control);
        self.headset_pads.extend(headset.vr.input_events());
        match began {
            Ok(Step::Frame) => {
                headset.began = Some(ui);
                HeadsetPass::Frame
            }
            Ok(Step::Idle) => {
                headset.began = None;
                HeadsetPass::Idle
            }
            Ok(Step::Ended) => {
                self.output
                    .info("The VR headset ended its session, so Play stopped.");
                self.stop();
                HeadsetPass::Out
            }
            Err(err) => {
                self.output.error(format!(
                    "The VR headset stopped taking frames, so Play stopped: {err:#}"
                ));
                self.stop();
                HeadsetPass::Out
            }
        }
    }

    /// The end of a headset frame, after the game's steps: draws the game
    /// into both eyes and ends the frame [`EditorApp::headset_begin`]
    /// began. `stepped` is false while the game is paused at a breakpoint:
    /// it holds still, its wearer still looks around in it, and their
    /// hands click nothing.
    pub(super) fn headset_draw(&mut self, ctx: &egui::Context, seconds: f32, stepped: bool) {
        if self.play.is_none() {
            return;
        }
        // Taken out for the frame, so the viewport can be handed both it
        // and the game.
        let Some(mut headset) = self.headset.take() else {
            return;
        };
        let began = headset.began.take();
        let shown = began.is_some();
        let mut input = began.unwrap_or_default();
        if !stepped {
            input.clicks.clear();
            input.scroll = 0.0;
        }
        if shown && headset.mirror.wanted() {
            let (width, height) = headset.mirror.size;
            headset.renderer.ask_eye_copy(width, height);
            headset.mirror.asked = Some(Instant::now());
        }
        // The game's particles and streaming, which its frame moved on.
        self.swap_play_effects();
        let console = self.dev_console_items();
        let (position, orientation) = self.viewport.camera_view();
        let output = self.play.as_ref().map(|session| {
            let own = session.wearer_parts();
            let stylesheets = self
                .project
                .as_ref()
                .map_or(&[][..], |project| project.stylesheets.as_slice());
            let scene = HeadsetScene {
                world: session.world(),
                assets: &self.assets,
                stylesheets,
                focused_text: self.focused_text,
                loading_screen: session.loading_screen(),
                hotbar: session.hotbar(),
                ability_bar: session.ability_bar(),
                quests: session.quest_tracker(),
                dialogue: session.dialogue_view(),
                leaderboard: session.leaderboard(),
                chat: Some((session.chat_lines(), self.chat_typing.clone())),
                prompts: session.prompts(),
                menu_open: session.menu_open(),
                cutscene: session.cutscene(),
                captions: session.captions(),
                console,
                poses: session.poses(),
                blends: session.blends(),
                camera: PlayCamera {
                    shown: session.shown_camera(axcenity_script::CameraState {
                        position,
                        orientation,
                    }),
                    holds: true,
                    through: session.looks_through(),
                    shake_at: Some(session.clock()),
                },
                // A LocalScript's change lasts until Stop; else the game's
                // own settings, if Play uses them.
                graphics: session
                    .graphics()
                    .or(self.play_graphics.as_ref())
                    .unwrap_or(&self.graphics),
                standing: session.drawn_wearer_standing(),
                own: &own,
                input,
                seconds,
                shown,
            };
            self.viewport
                .headset_frame(&mut headset.vr, &mut headset.renderer, scene)
        });
        self.swap_play_effects();
        if let Some(picture) = headset.renderer.take_eye_copy() {
            headset.mirror.show(ctx, &picture);
        }
        headset.rate.count(shown);
        self.headset = Some(headset);
        let Some(mut output) = output else {
            return;
        };
        if let Some(render) = output.render {
            self.profiler.record_render(render);
            self.profiler
                .record_setup(&self.graphics, self.viewport.pixel_size());
        }
        self.profiler.record_shader_errors(&output.shader_errors);
        for error in output.shader_errors.drain(..) {
            self.output.error(error.to_string());
        }
        if stepped {
            self.take_game_ui(&mut output);
        }
    }

    /// One frame of the headset's with nothing from the keyboard: waits
    /// for the headset, steps the game with what the controllers did and
    /// draws it into both eyes. Paused at a breakpoint, the game holds
    /// still and its wearer still looks around in it. A headset that
    /// isn't showing the game still gets the game's step, undrawn.
    fn headset_step(&mut self, ctx: &egui::Context) -> HeadsetPass {
        let pass = self.headset_begin();
        if pass == HeadsetPass::Out {
            return pass;
        }
        if self.paused() {
            // What the controllers do meanwhile waits for Continue: a
            // stick let go must be heard.
            self.headset_draw(ctx, 0.0, false);
            return pass;
        }
        let now = Instant::now();
        let seconds = self
            .last_frame
            .map_or(0.0, |last| (now - last).as_secs_f64())
            .min(super::MAX_FRAME_SECONDS);
        self.last_frame = Some(now);
        self.navigate_play_ui(seconds as f32);
        let input = std::mem::take(&mut self.pending_game_input);
        let activation = self.pending_ui_activation.take();
        let focus_lost = self.pending_focus_lost.take();
        self.note_dev_frame(seconds);
        let seconds = seconds * self.dev.time_scale;
        self.play_frame(seconds, &input, activation, focus_lost);
        self.headset_draw(ctx, seconds as f32, true);
        pass
    }

    /// More frames for the headset before the editor's window is redrawn
    /// (the keyboard's keys came with the pass's first frame, which began
    /// at `since`). A headset that isn't showing the game paces nothing:
    /// it gets one step a pass, as the Scene View does.
    pub(super) fn headset_more_frames(&mut self, ctx: &egui::Context, since: Instant) {
        while since.elapsed() < EDITOR_EVERY
            && self.playing()
            && !self.paused()
            && self.headset_step(ctx) == HeadsetPass::Frame
        {}
    }

    /// The game in the headset while the editor's own window is hidden
    /// (covered, minimized, on another desktop, the screen locked): no
    /// pass of the editor's UI runs then, and the game plays on from
    /// here ([`eframe::App::logic`]) with its controllers alone. The
    /// windowing layer rests between calls while the window is hidden,
    /// so each call runs the headset's frames for a while
    /// ([`HIDDEN_FOR`]).
    pub(super) fn headset_frames_unseen(&mut self, ctx: &egui::Context) {
        self.headset_poll(ctx, None);
        if !self.in_headset() {
            return;
        }
        let since = Instant::now();
        while self.headset_step(ctx) == HeadsetPass::Frame && since.elapsed() < HIDDEN_FOR {}
        if self.in_headset() {
            ctx.request_repaint();
        }
    }

    /// The Scene View while Play waits for the headset or the game is
    /// played in it: the wait, or what its wearer sees.
    pub(super) fn headset_pane(&mut self, ui: &mut egui::Ui) {
        // The tool panel and overlays place themselves by the Scene View,
        // which isn't drawn now.
        self.viewport_rect = None;
        if self.in_headset() {
            self.headset_mirror(ui);
        } else {
            self.headset_wait(ui);
        }
    }

    fn headset_wait(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, palette.panel);
        let waited = self
            .headset_start
            .as_ref()
            .map_or(Duration::ZERO, |start| start.since.elapsed());
        let mut cancel = false;
        let mut here = false;
        ui.add_space((rect.height() * 0.3 - 60.0).max(theme::space::L));
        ui.vertical_centered(|ui| {
            ui.set_max_width(rect.width().min(380.0));
            ui.label(
                egui::RichText::new(icons::VIRTUAL_REALITY)
                    .size(theme::type_scale::DISPLAY)
                    .color(palette.text_weak),
            );
            ui.add_space(theme::space::XS);
            ui.label(
                egui::RichText::new("Looking for the VR headset")
                    .family(theme::medium_family())
                    .size(theme::type_scale::HEADING)
                    .color(palette.text_strong),
            );
            ui.add(
                egui::Label::new(
                    egui::RichText::new(format!(
                        "Play starts in the headset when it answers ({} s so far). Start its \
                         link on this computer (SteamVR, WiVRn, the Quest's Link) and put the \
                         headset on.",
                        waited.as_secs()
                    ))
                    .color(palette.text_weak),
                )
                .wrap(),
            );
            ui.add_space(theme::space::S);
            ui.spinner();
            ui.add_space(theme::space::M);
            ui.horizontal_wrapped(|ui| {
                here = ui
                    .add(widgets::button(
                        Role::Primary,
                        Some(icons::CUBE),
                        "Play Here",
                        &palette,
                    ))
                    .tip(
                        "Play in this Scene View instead, this time. The Play menu still \
                         starts in the headset next time.",
                    )
                    .clicked();
                cancel = ui
                    .add(widgets::button(Role::Secondary, None, "Cancel", &palette))
                    .tip("Stop waiting for the headset and go back to editing.")
                    .clicked();
            });
        });
        if here {
            self.play_here_once();
        } else if cancel {
            self.cancel_headset();
        }
    }

    fn headset_mirror(&mut self, ui: &mut egui::Ui) {
        let palette = theme::palette(ui.ctx());
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0, egui::Color32::BLACK);
        let pixels = rect.size() * ui.ctx().pixels_per_point();
        let (status, picture) = match &mut self.headset {
            Some(headset) => {
                headset.mirror.seen = Some(Instant::now());
                headset.mirror.size = mirror_size(pixels);
                let status = match (headset.rate.showing, headset.rate.last) {
                    (true, Some(rate)) => format!("In the VR headset · {}", rate_text(rate)),
                    (true, None) => "In the VR headset".to_owned(),
                    (false, _) => "The VR headset isn't showing the game".to_owned(),
                };
                (
                    status,
                    headset.mirror.texture.as_ref().map(egui::TextureHandle::id),
                )
            }
            None => return,
        };
        if let Some(picture) = picture {
            let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            ui.painter()
                .image(picture, rect, whole, egui::Color32::WHITE);
        }
        let mut stop = false;
        let mut here = false;
        let bar = egui::Rect::from_min_size(
            rect.min + egui::vec2(theme::space::M, theme::space::M),
            egui::vec2((rect.width() - 2.0 * theme::space::M).max(0.0), 0.0),
        );
        let mut over = ui.new_child(egui::UiBuilder::new().max_rect(bar));
        egui::Frame::popup(over.style()).show(&mut over, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(theme::with_icon(icons::VIRTUAL_REALITY, &status))
                        .color(palette.text_strong),
                )
                .on_hover_text(
                    "What the headset's left eye sees. The game's frames wait for the headset, \
                     not for this monitor; this window is redrawn about 30 times a second \
                     meanwhile.",
                );
                stop = ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(filled_icons::STOP),
                        "Stop",
                        &palette,
                    ))
                    .tip("Stop the game and go back to editing (Shift+F5).")
                    .clicked();
                here = ui
                    .add(widgets::button(
                        Role::Secondary,
                        Some(icons::CUBE),
                        "Play Here",
                        &palette,
                    ))
                    .tip(
                        "Move the game into this Scene View, for this Play. The Play menu \
                         still starts in the headset next time.",
                    )
                    .clicked();
            });
        });
        if stop {
            self.stop();
        } else if here {
            self.close_headset();
        }
    }

    /// Starts Play in the Scene View without changing the Play menu's
    /// choice.
    fn play_here_once(&mut self) {
        self.cancel_headset();
        let chosen = std::mem::replace(&mut self.play_window, PlayWindow::Viewport);
        self.play();
        self.play_window = chosen;
    }
}

impl MirrorView {
    /// Whether a copy of the eye should be asked for with the next frame.
    fn wanted(&self) -> bool {
        self.size.0 > 0
            && self
                .seen
                .is_some_and(|seen| seen.elapsed() < Duration::from_millis(500))
            && self
                .asked
                .is_none_or(|asked| asked.elapsed() >= MIRROR_EVERY)
    }

    fn show(&mut self, ctx: &egui::Context, picture: &axcenity_render::EyePicture) {
        let size = [picture.size.0 as usize, picture.size.1 as usize];
        let image = egui::ColorImage::from_rgba_unmultiplied(size, &picture.pixels);
        match &mut self.texture {
            Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
            None => {
                self.texture =
                    Some(ctx.load_texture("headset mirror", image, egui::TextureOptions::LINEAR));
            }
        }
    }
}

/// Starts looking for the headset on a thread of its own, since the
/// runtime may not answer until the headset is put on. Tests reach for no
/// headset: they get the sending end, to answer with themselves.
fn look_for_headset(
    title: String,
    graphics: axcenity_render::GraphicsSettings,
) -> std::io::Result<(mpsc::Receiver<Made>, Option<mpsc::Sender<Made>>)> {
    let (send, made) = mpsc::channel();
    if cfg!(test) {
        return Ok((made, Some(send)));
    }
    std::thread::Builder::new()
        .name("headset start".to_owned())
        .spawn(move || {
            // No window of the editor's is on the headset's graphics
            // device: the Scene View reads its copy back.
            let made = axcenity_vr_play::start(None, &title, |_| graphics);
            let _ = send.send(made);
        })?;
    Ok((made, None))
}

/// A frame rate as the status line says it: whole frames, and a decimal
/// below ten (a software renderer's fraction of a frame a second isn't
/// "0").
fn rate_text(rate: f32) -> String {
    if rate >= 9.95 {
        format!("{rate:.0} frames a second")
    } else if (rate - 1.0).abs() < 0.05 {
        "1 frame a second".to_owned()
    } else {
        format!("{rate:.1} frames a second")
    }
}

/// The size to copy the eye at for a Scene View of `pixels`: its shape,
/// no wider than [`MIRROR_WIDEST`], in whole steps of 8 pixels so the
/// picture isn't made again for every pixel a pane is dragged by.
fn mirror_size(pixels: egui::Vec2) -> (u32, u32) {
    if pixels.x < 8.0 || pixels.y < 8.0 {
        return (0, 0);
    }
    let scale = (MIRROR_WIDEST / pixels.x).min(1.0);
    let step = |length: f32| ((length * scale / 8.0).round() as u32).max(1) * 8;
    (step(pixels.x), step(pixels.y))
}

#[cfg(test)]
#[path = "headset_play_tests.rs"]
mod app_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_line_says_a_low_frame_rate_with_a_decimal() {
        assert_eq!(rate_text(89.6), "90 frames a second");
        assert_eq!(rate_text(72.0), "72 frames a second");
        assert_eq!(rate_text(0.4), "0.4 frames a second");
        assert_eq!(rate_text(1.02), "1 frame a second");
        assert_eq!(rate_text(9.97), "10 frames a second");
    }

    #[test]
    fn the_mirror_is_the_scene_views_shape_and_no_wider_than_its_limit() {
        // Small panes are copied pixel for pixel, in steps of 8.
        assert_eq!(mirror_size(egui::vec2(640.0, 360.0)), (640, 360));
        assert_eq!(mirror_size(egui::vec2(643.0, 361.0)), (640, 360));
        // A big one is scaled down, keeping its shape.
        assert_eq!(mirror_size(egui::vec2(1920.0, 1080.0)), (960, 544));
        assert_eq!(mirror_size(egui::vec2(3840.0, 1600.0)), (960, 400));
        // A pane too small to show anything asks for nothing.
        assert_eq!(mirror_size(egui::vec2(4.0, 300.0)), (0, 0));
    }

    #[test]
    fn the_rate_counts_only_frames_the_headset_showed() {
        let mut rate = Rate::new();
        rate.count(true);
        assert!(rate.showing);
        assert_eq!(rate.last, None, "not before a second has passed");
        rate.since = Instant::now() - Duration::from_secs(2);
        rate.frames = 143;
        rate.count(true);
        let last = rate.last.expect("counted over the two seconds");
        assert!((last - 72.0).abs() < 1.0, "{last}");
        assert_eq!(rate.frames, 0);
        rate.count(false);
        assert!(!rate.showing);
        assert_eq!(rate.frames, 0);
    }
}
