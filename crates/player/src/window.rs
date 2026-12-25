//! The window's events ([`ApplicationHandler`]): resizing, keys, the mouse,
//! focus and redraws, which run a frame; plus the small helpers they use.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use super::vr_start::{ASK_AGAIN, Claim, OPTIONAL_WAIT, VrStart, waiting_title};
use super::*;

/// Seconds since `last_frame` (0 for the first frame), and records now as the latest frame.
///
/// This takes only the `last_frame` field rather than all of `App`, so it can
/// be called while other fields of `App` are borrowed.
/// Draws with `settings` from the next frame in `window`, logging anything
/// the GPU can't do. On a dense screen, built-in graphics draw fewer pixels
/// than the window has (`GraphicsSettings::render_scale_on`).
pub(crate) fn set_graphics(
    renderer: &mut Renderer,
    settings: &GraphicsSettings,
    window: Option<&Window>,
) {
    renderer.set_graphics(&GraphicsSettings {
        pixels_per_point: window.map(|window| window.scale_factor() as f32),
        ..settings.clone()
    });
    for note in &renderer.graphics().notes {
        log::info!("graphics: {note}");
    }
}

/// The display's refresh is asked for again every this many shown frames.
pub(crate) const REFRESH_ASKED_EVERY: u64 = 30;

/// Whether shown frame number `frame` asks the display for its refresh
/// again. A new window under Wayland isn't on a display yet and has none
/// to say, and a window can be moved to another display with no event
/// that says so.
pub(crate) fn asks_refresh_on(frame: u64) -> bool {
    frame.is_multiple_of(REFRESH_ASKED_EVERY)
}

/// How often `window`'s display refreshes, where it says.
pub(crate) fn refresh_of(window: &Window) -> Option<Duration> {
    let millihertz = window.current_monitor()?.refresh_rate_millihertz()?;
    (millihertz > 0).then(|| Duration::from_secs_f64(1000.0 / f64::from(millihertz)))
}

/// A frame as the pacer sees it (`axcenity_render::FramePacer`): the time
/// since the last frame started, the CPU's work in this one (its steps
/// less the time `blocked` handing the picture over) and whether it
/// waited for an earlier frame's GPU work (`gpu_wait`, part of `blocked`).
pub(crate) fn paced(
    seconds_since_last: f32,
    steps: Duration,
    blocked: Duration,
    gpu_wait: Duration,
) -> axcenity_render::PacedFrame {
    /// Asking whether a finished frame is finished takes a few
    /// microseconds: less than this wasn't waiting.
    const WAITED: Duration = Duration::from_micros(300);
    axcenity_render::PacedFrame {
        interval: Duration::from_secs_f32(seconds_since_last.max(0.0)),
        cpu: steps.saturating_sub(blocked),
        waited_for_gpu: gpu_wait >= WAITED,
    }
}

/// How long a frame that wasn't shown (the window is minimized or covered)
/// lasts: the game keeps stepping, 30 times a second, without a display to
/// pace it. Before, such frames came as fast as the loop turned over.
const HIDDEN_FRAME: Duration = Duration::from_nanos(33_333_333);

/// How long a redraw that was asked for may take to come before the
/// window counts as hidden. Under Wayland a minimized or covered window
/// is never asked to draw, so the game would stop altogether; any display
/// that is showing the window asks far sooner than this.
const REDRAW_OVERDUE: Duration = Duration::from_millis(250);

/// What the event loop knows when it has nothing left to handle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Waiting {
    /// When the last frame started, if one has.
    pub(crate) last_started: Option<Instant>,
    /// The last frame wasn't drawn because the window can't show one
    /// (`Renderer::hidden`: minimized, covered).
    pub(crate) hidden: bool,
    /// Frames are being stepped without drawing since a redraw went
    /// unanswered ([`NextFrame::StepUnseen`]), until one comes.
    pub(crate) unseen: bool,
    /// When the redraw now waited for was asked for.
    pub(crate) asked_at: Option<Instant>,
}

/// What the event loop does about the next frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum NextFrame {
    /// Ask for a redraw and sleep until it comes as an event, or until
    /// `give_up`, when the window counts as hidden.
    Redraw { give_up: Instant },
    /// Sleep until then, and look again: a hidden window's frames are
    /// spaced out, since showing them doesn't pace them.
    Sleep(Instant),
    /// Run a frame without drawing it, now: nothing is asking for
    /// frames, and the game goes on (a hosted game still serves).
    StepUnseen,
}

/// What to do about the next frame at `now` (see [`NextFrame`]).
pub(crate) fn next_frame(now: Instant, waiting: Waiting) -> NextFrame {
    let spaced = waiting.last_started.map(|started| started + HIDDEN_FRAME);
    if waiting.unseen {
        // Still unasked: a frame every `HIDDEN_FRAME`.
        return match spaced.filter(|due| *due > now) {
            Some(due) => NextFrame::Sleep(due),
            None => NextFrame::StepUnseen,
        };
    }
    if waiting.hidden
        && let Some(due) = spaced.filter(|due| *due > now)
    {
        return NextFrame::Sleep(due);
    }
    let give_up = waiting.asked_at.unwrap_or(now) + REDRAW_OVERDUE;
    if give_up <= now {
        NextFrame::StepUnseen
    } else {
        NextFrame::Redraw { give_up }
    }
}

/// Whether `--bench` keeps vertical sync and the display's pacing:
/// `AXCENITY_VSYNC` says `on` or `1`.
pub(crate) fn bench_as_played(value: Option<&str>) -> bool {
    asks_on(value)
}

/// Whether an environment switch's `value` says `on` or `1`.
pub(crate) fn asks_on(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("on" | "1")
    )
}

pub(crate) fn frame_seconds(last_frame: &mut Option<Instant>) -> f32 {
    let now = Instant::now();
    let seconds = last_frame.map_or(0.0, |last| (now - last).as_secs_f32());
    *last_frame = Some(now);
    seconds.min(MAX_FRAME_SECONDS)
}

/// Records a key press or release. Keys are physical positions, so the same
/// keys work on AZERTY and other layouts.
pub(crate) fn set_move_key(keys: &mut MoveKeys, key: KeyCode, pressed: bool) {
    let held = match key {
        KeyCode::KeyW => &mut keys.forward,
        KeyCode::KeyS => &mut keys.back,
        KeyCode::KeyA => &mut keys.left,
        KeyCode::KeyD => &mut keys.right,
        KeyCode::KeyE => &mut keys.up,
        KeyCode::KeyQ => &mut keys.down,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => &mut keys.slow,
        _ => return,
    };
    *held = pressed;
}

/// The camera as `workspace.CurrentCamera` shows it to LocalScripts.
pub(crate) fn camera_state(camera: &FlyCamera) -> CameraState {
    let (position, orientation) = camera.view();
    CameraState {
        position,
        orientation,
    }
}

/// Mouse wheel notches in a scroll, away from the player (toward the
/// screen) positive. Touchpads report pixels instead of notches.
/// How far the wheel scrolls a ScrollingFrame, in pixels across and down
/// (down moves its content up).
pub(crate) fn wheel_pixels(delta: MouseScrollDelta) -> [f32; 2] {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => [-x * PIXELS_PER_NOTCH, -y * PIXELS_PER_NOTCH],
        MouseScrollDelta::PixelDelta(position) => [-position.x as f32, -position.y as f32],
    }
}

pub(crate) fn wheel_notches(delta: MouseScrollDelta) -> f32 {
    match delta {
        MouseScrollDelta::LineDelta(_, y) => y,
        MouseScrollDelta::PixelDelta(position) => position.y as f32 / PIXELS_PER_NOTCH,
    }
}

/// While looking around, hides the cursor and keeps it from leaving the window.
pub(crate) fn capture_mouse(window: &Window, captured: bool) {
    let result = if captured {
        // `Locked` keeps the cursor still (macOS, Wayland). Windows and X11
        // only offer `Confined`, which keeps it inside the window.
        window
            .set_cursor_grab(CursorGrabMode::Locked)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
    } else {
        window.set_cursor_grab(CursorGrabMode::None)
    };
    // Looking around still works without the grab, so this isn't an error.
    if let Err(err) = result {
        log::debug!("could not grab the mouse cursor: {err}");
    }
    window.set_cursor_visible(!captured);
}

/// `AXCENITY_TEST_SUSPEND_EVERY=<frames>`: let go of the window's surface
/// and take a new one every so many frames shown, as Android and iOS do
/// when the app goes to the background and back, which desktop windows
/// never do. A soak switch for the desktop (AXP1-D); `None` when unset.
fn suspend_every(value: Option<&str>) -> Option<u32> {
    value?.trim().parse().ok().filter(|&frames| frames > 0)
}

/// How often the event loop looks for the renderer while it is made.
const STARTING_CHECK: Duration = Duration::from_millis(30);

/// The window's renderer being made on a thread of its own: opening the
/// device and compiling every pipeline took 13 to 48 s on a Radeon 610M
/// under DirectX 12 (AXP1 Windows checks, 2026-12-02), and a window whose
/// thread is busy that long is "Not Responding" on Windows, ignores its
/// close button, and on Android would be "isn't responding".
pub(crate) struct Starting {
    made: mpsc::Receiver<anyhow::Result<Started>>,
    /// A suspend came while it was made: the surface it draws into is gone.
    surface_lost: bool,
    /// And a resume after it: the window has a surface again.
    back: bool,
    /// The VR headset this start asks for, if it asks for one (VR8).
    asking: Option<Asking>,
    /// A game that needs a headset found none: when it asks again.
    again_at: Option<Instant>,
}

/// A headset asked for as the game starts (`vr_start.rs`).
struct Asking {
    start: VrStart,
    /// Whether the headset or the window's own renderer gets the window.
    claim: Claim,
    since: Instant,
}

/// Picks the graphics settings to start with once the card is known.
/// Kept by the game (`App::chooser`) to be asked again: a game that
/// waited for a headset starts a renderer a second time.
pub(crate) type Chooser = Arc<dyn Fn(&Capabilities) -> GraphicsSettings + Send + Sync>;

/// What [`Starting`] makes.
struct Started {
    renderer: Renderer,
    /// The settings picked for the card.
    settings: GraphicsSettings,
    /// The headset's session, for a game played in one (`--vr`).
    vr: Option<vr::Vr>,
}

impl Starting {
    /// Makes a renderer for `window` on a new thread, with the settings
    /// `settings` picks for the card. The window's surface is made here,
    /// on the window's own thread, as macOS and iOS need.
    fn begin(window: &Arc<Window>, settings: Chooser) -> anyhow::Result<Self> {
        let surface = axcenity_render::WindowSurface::new(window.clone())?;
        let size = drawn_size(window);
        let (send, made) = mpsc::channel();
        // A web page has one thread and can't wait: the browser's WebGPU
        // answers later, on the page's own task queue, and the frame loop
        // checks `made` meanwhile as on desktop.
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let mut chosen = None;
            let renderer = Renderer::on_surface(surface, size.width, size.height, |capabilities| {
                let settings = settings(capabilities);
                chosen = Some(settings.clone());
                settings
            })
            .await;
            let made = renderer.map(|renderer| Started {
                renderer,
                settings: chosen.unwrap_or_default(),
                vr: None,
            });
            let _ = send.send(made);
        });
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::Builder::new()
            .name("graphics start".to_owned())
            .spawn(move || {
                let mut chosen = None;
                // GPU setup is `async`; `pollster::block_on` simply waits
                // for it to finish.
                let renderer = pollster::block_on(Renderer::on_surface(
                    surface,
                    size.width,
                    size.height,
                    |capabilities| {
                        let settings = settings(capabilities);
                        chosen = Some(settings.clone());
                        settings
                    },
                ));
                let made = renderer.map(|renderer| Started {
                    renderer,
                    settings: chosen.unwrap_or_default(),
                    vr: None,
                });
                // The player may have closed meanwhile: nobody to tell.
                let _ = send.send(made);
            })?;
        Ok(Self {
            made,
            surface_lost: false,
            back: false,
            asking: None,
            again_at: None,
        })
    }

    /// [`Starting::begin`] for a game played in a VR headset, called
    /// `game` in the headset's menus: the thread finds the headset first
    /// and makes the renderer on the graphics device its runtime asks
    /// for. The window's surface is made on the thread, after the device:
    /// the headset's runtime makes the graphics instance a surface
    /// belongs to, and Windows and Linux let any thread make one. `start`
    /// is why a headset is asked for (`--vr`, or the game's VR setting).
    fn begin_in_headset(
        window: Arc<Window>,
        game: String,
        settings: Chooser,
        start: VrStart,
    ) -> anyhow::Result<Self> {
        let (send, made) = mpsc::channel();
        let claim = Claim::default();
        let theirs = claim.clone();
        std::thread::Builder::new()
            .name("graphics start".to_owned())
            .spawn(move || {
                let mut chosen = None;
                // The window shows a copy of the left eye.
                let size = drawn_size(&window);
                let mirror = Some((vr::Mirror::from(window), (size.width, size.height)));
                let started = vr::start_if(
                    mirror,
                    &game,
                    |capabilities| {
                        let settings = settings(capabilities);
                        chosen = Some(settings.clone());
                        settings
                    },
                    // A game that plays in the window when no headset
                    // answers soon may have gone on without it.
                    move || theirs.headset_takes(),
                )
                .context(if start == VrStart::Must {
                    "--vr"
                } else {
                    "the game's VR setting"
                });
                let made = started.map(|(renderer, vr)| Started {
                    renderer,
                    settings: chosen.unwrap_or_default(),
                    vr: Some(vr),
                });
                let _ = send.send(made);
            })?;
        Ok(Self {
            made,
            surface_lost: false,
            back: false,
            asking: Some(Asking {
                start,
                claim,
                since: Instant::now(),
            }),
            again_at: None,
        })
    }

    /// The renderer once it's made (or why it couldn't be), else `None`.
    fn ready(&self) -> Option<anyhow::Result<Started>> {
        match self.made.try_recv() {
            Ok(made) => Some(made),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!(
                "the graphics setup stopped before it finished"
            ))),
        }
    }
}

/// The size the window's picture is drawn at, in physical pixels: the
/// window's inside on desktop and Android. On iOS winit's inside is only
/// the safe area (clear of the notch and home bar), while the view and its
/// surface cover the whole screen, as `Resized` reports, so it's the
/// outside there; the safe area goes to the touch controls instead
/// (`ios_safe_area`).
/// In a web page, gives the window's canvas `size` pixels: winit sizes
/// the canvas on the page, and the program says how many pixels it holds.
/// Nothing elsewhere.
pub(crate) fn fit_canvas(window: &Window, size: winit::dpi::PhysicalSize<u32>) {
    #[cfg(target_arch = "wasm32")]
    {
        use winit::platform::web::WindowExtWebSys;
        if let Some(canvas) = window.canvas() {
            canvas.set_width(size.width.max(1));
            canvas.set_height(size.height.max(1));
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (window, size);
}

/// Whether the window's surface lasts while the app is in the background
/// (iOS), rather than being given up and made again (Android).
const KEEPS_SURFACE_IN_BACKGROUND: bool = cfg!(target_os = "ios");

pub(crate) fn drawn_size(window: &Window) -> winit::dpi::PhysicalSize<u32> {
    if cfg!(target_os = "ios") {
        window.outer_size()
    } else {
        window.inner_size()
    }
}

/// On iOS, what the notch or Dynamic Island and the home bar cover of the
/// window: left, top, right, bottom in physical pixels, from the view's
/// own safe area (`ios_scene::safe_area`; winit's `inner_position` and
/// `inner_size` gave an iPhone held sideways the upright insets). `None`
/// elsewhere.
fn ios_safe_area(window: &Window) -> Option<[f32; 4]> {
    #[cfg(target_os = "ios")]
    return crate::ios_scene::safe_area(window);
    #[cfg(not(target_os = "ios"))]
    {
        let _ = window;
        None
    }
}

/// Keeps `fingers` (the fingers on the screen and where) up to date with
/// one touch.
pub(crate) fn follow_finger(
    fingers: &mut std::collections::BTreeMap<u64, [f32; 2]>,
    id: u64,
    state: UserInputState,
    at: [f32; 2],
) {
    match state {
        UserInputState::Begin | UserInputState::Change => {
            fingers.insert(id, at);
        }
        _ => {
            fingers.remove(&id);
        }
    }
}

/// A key as the game hears it: Android's Back button is Escape, which
/// opens and closes the game menu (and leaves the app, unhandled, to
/// Android, which would close it).
fn phone_key(code: KeyCode) -> KeyCode {
    if cfg!(target_os = "android") && code == KeyCode::BrowserBack {
        KeyCode::Escape
    } else {
        code
    }
}

impl ApplicationHandler for App {
    /// Android and iOS: the app went to the background. The game draws
    /// nothing until `resumed`, and stands still and silent meanwhile
    /// (`go_to_background`). On Android the window's surface is going
    /// away: the game keeps its GPU device and everything on it, and takes
    /// the new surface when it's back.
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        // iOS keeps the view and its Metal layer, so the surface stays: a
        // new one for the same view stacks another layer on it, and the
        // game came back from the background at 3.5 frames a second.
        if KEEPS_SURFACE_IN_BACKGROUND {
            self.go_to_background();
            return;
        }
        if let Some(renderer) = &mut self.renderer {
            renderer.release_surface();
        }
        if let Some(starting) = &mut self.starting {
            starting.surface_lost = true;
            starting.back = false;
        }
        self.go_to_background();
    }

    /// Called when the app is ready to create windows (at startup on desktop),
    /// and on Android and iOS when the app comes back from the background.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(starting) = &mut self.starting {
            // Its surface is taken again once the renderer is made.
            starting.back = starting.surface_lost;
            self.come_back();
            return;
        }
        if self.window.is_some() {
            self.come_back();
        }
        if let Some(window) = &self.window {
            // Back from the background: the same GPU and everything on it
            // draws into the window's new surface.
            if let Some(renderer) = &mut self.renderer
                && !renderer.has_surface()
            {
                let size = drawn_size(window);
                if let Err(err) = renderer.attach_surface(window.clone(), size.width, size.height) {
                    return self.fail(event_loop, err);
                }
                window.request_redraw();
            }
            return;
        }

        let mut attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_window_icon(icon::game_icon(self.icon.as_deref()));
        // A phone's window is the screen. (winit 0.30 on iOS makes the
        // window the size asked for, in points: 1280 x 720 of them was
        // three screens wide on an iPhone, and showed its corner.)
        if !cfg!(any(target_os = "android", target_os = "ios")) {
            attributes = attributes.with_inner_size(DEFAULT_WINDOW_SIZE);
        }
        // `--size`, else `AXCENITY_WINDOW_SIZE=1920x1080` (physical pixels),
        // for benchmarks that need the same window every run, in every engine.
        let size = self.window_size.or_else(|| {
            window_size_override(std::env::var("AXCENITY_WINDOW_SIZE").ok().as_deref())
        });
        if let Some((width, height)) = size {
            attributes = attributes.with_inner_size(winit::dpi::PhysicalSize::new(width, height));
        }
        // In a web page the window is a canvas, added to the page's
        // `#axcenity` element (else its body) and filling it.
        #[cfg(target_arch = "wasm32")]
        {
            use winit::platform::web::WindowAttributesExtWebSys;
            attributes = attributes.with_append(true).with_prevent_default(true);
        }
        let window = match event_loop.create_window(attributes) {
            Ok(window) => Arc::new(window),
            Err(err) => return self.fail(event_loop, err.into()),
        };
        fit_canvas(&window, drawn_size(&window));
        self.update_safe_area();
        // The player's display mode, unless a benchmark holds the window
        // to one size.
        if size.is_none() && self.bench.is_none() {
            super::display::apply(&window, super::display::load(self.data_folder.as_deref()));
        }

        // `AXCENITY_FRAME_CALLBACKS=on`: every frame waits for the display,
        // as before frames were paced (to compare, and as a way back).
        self.pacer = if asks_on(std::env::var("AXCENITY_FRAME_CALLBACKS").ok().as_deref()) {
            axcenity_render::FramePacer::always_waiting(refresh_of(&window))
        } else {
            axcenity_render::FramePacer::new(refresh_of(&window))
        };
        // The window answers while its renderer is made (`Starting`);
        // `about_to_wait` takes it when it's ready.
        // The settings to start with, worked out on the graphics thread
        // once the card is known, so the pipelines are made only once.
        let folder = self.data_folder.clone();
        let ray_traced_start = self.ray_traced_start;
        let fixed = self.fixed_graphics.clone();
        // A LocalScript may have changed them as it started.
        let change = self.sim.scripts.take_graphics_change();
        let settings: Chooser = Arc::new(move |capabilities: &Capabilities| {
            let folder = folder.as_deref();
            let settings = match change.clone() {
                Some(change) => graphics::changed(folder, change, capabilities),
                None => graphics::start(folder, capabilities, ray_traced_start),
            };
            // `--quality` or `--graphics`: held for the run, not saved.
            match fixed.clone() {
                Some(fixed) => graphics::fit_machine(fixed, capabilities),
                None => settings,
            }
        });
        self.chooser = Some(settings.clone());
        // In a headset by `--vr` or the game's VR setting (`vr_start.rs`),
        // else in the window.
        let starting = match self.vr_start {
            VrStart::Window => Starting::begin(&window, settings),
            start => {
                if start != VrStart::IfThere {
                    // A game that may play in the window says nothing
                    // of headsets to someone at a monitor.
                    window.set_title(&waiting_title(self.game_name(), None));
                }
                let game = self.game_name().to_owned();
                Starting::begin_in_headset(window.clone(), game, settings, start)
            }
        };
        match starting {
            Ok(starting) => self.starting = Some(starting),
            Err(err) => return self.fail(event_loop, err),
        }
        self.window = Some(window);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if self.window.is_none() || self.renderer.is_none() {
            // Closing works while the renderer is still being made.
            if matches!(event, WindowEvent::CloseRequested) {
                event_loop.exit();
            }
            return;
        }

        if self.show_splash && self.splash.covers() {
            match &event {
                WindowEvent::KeyboardInput { event: key, .. }
                    if key.state == ElementState::Pressed && !key.repeat =>
                {
                    self.splash.skip();
                }
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    ..
                } => self.splash.skip(),
                _ => {}
            }
            match &event {
                WindowEvent::CloseRequested
                | WindowEvent::Resized(_)
                | WindowEvent::RedrawRequested
                | WindowEvent::Focused(_) => {}
                _ => return,
            }
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(window) = &self.window {
                    fit_canvas(window, size);
                }
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
                // A phone turned, or its system bars came or went.
                self.update_safe_area();
                // Going full screen or moving to another display comes
                // with a new size, and perhaps another refresh rate.
                if let Some(window) = &self.window {
                    self.pacer.set_refresh(refresh_of(window));
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let mut pointer = [position.x as f32, position.y as f32];
                // In a headset the screen is the panel, whatever size the
                // window showing an eye is: the mouse reaches all of it.
                if let (Some(vr), Some(window)) = (&self.vr, &self.window) {
                    let (screen, window) = (vr.screen(), window.inner_size());
                    pointer[0] *= screen.0 as f32 / window.width.max(1) as f32;
                    pointer[1] *= screen.1 as f32 / window.height.max(1) as f32;
                }
                self.pointer = Some(pointer);
                // `--touch`: a held left button is a finger moving.
                if self.mouse_as_touch && self.touch_mouse_down {
                    self.touches
                        .push((0, axcenity_core::UserInputState::Change, pointer));
                }
            }
            WindowEvent::CursorLeft { .. } => self.pointer = None,
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                let key = match event.physical_key {
                    PhysicalKey::Code(code) => Some(phone_key(code)),
                    PhysicalKey::Unidentified(_) => None,
                };
                // F9, and every key while the Game Console is open
                // (Phase 71).
                if self.console_key(key, pressed, event.repeat, event.text.as_deref()) {
                    return;
                }
                if self.chat_typing.is_some() {
                    self.type_chat(&event);
                    if let Some(key) = key.and_then(script_key) {
                        self.push_key(key, pressed, true);
                    }
                } else if pressed
                    && key == Some(KeyCode::Slash)
                    && axcenity_ui::chat_enabled(&self.sim.world)
                    && !self.sim.scripts.menu_open()
                {
                    // `/` opens the chat (Phase 67).
                    self.chat_typing = Some(String::new());
                } else if self.text_focus.is_some() {
                    self.type_text(&event);
                    // Scripts hear typed keys, as the UI's.
                    if let Some(key) = key.and_then(script_key) {
                        self.push_key(key, pressed, true);
                    }
                } else if let Some(code) = key {
                    // A press that moves focus is the UI's, not the game's.
                    let shift = self.held_keys.contains(&axcenity_core::KeyCode::LeftShift)
                        || self.held_keys.contains(&axcenity_core::KeyCode::RightShift);
                    let script = script_key(code);
                    if pressed
                        && let Some(key) = script
                        && let Some(nav) = axcenity_ui::nav_key(&self.input.map, key, shift)
                        && self.ui.takes(&self.sim.world, nav)
                    {
                        self.nav_keys.push(nav);
                        self.push_key(key, true, true);
                        return;
                    }
                    set_move_key(&mut self.keys, code, pressed);
                    if let Some(key) = script {
                        self.push_key(key, pressed, false);
                    }
                }
            }
            // `--touch`: the left button is finger 0.
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } if self.mouse_as_touch => {
                let pressed = state == ElementState::Pressed;
                if pressed != self.touch_mouse_down {
                    self.touch_mouse_down = pressed;
                    let phase = if pressed {
                        axcenity_core::UserInputState::Begin
                    } else {
                        axcenity_core::UserInputState::End
                    };
                    self.touches
                        .push((0, phase, self.pointer.unwrap_or_default()));
                }
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.ui_mouse_events.push(state == ElementState::Pressed),
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                // The right button looks around, unless a script holds the cursor.
                if button == MouseButton::Right {
                    self.looking = pressed;
                    if self.mouse.0 == MouseBehavior::Default
                        && let Some(window) = &self.window
                    {
                        // Zoomed in to the eyes it stays held either way.
                        let held = self.looking || self.eyes_look;
                        capture_mouse(window, held);
                        window.set_cursor_visible(!held && self.mouse.1);
                    }
                }
                if let Some(button) = input::mouse_button(button) {
                    self.input.push(InputEvent::new(InputKind::MouseButton {
                        button,
                        pressed,
                        position: self.pointer.unwrap_or_default(),
                    }));
                }
            }
            // Over a ScrollingFrame the wheel scrolls it; with a Tool in
            // hand it goes through the hotbar; elsewhere it zooms.
            WindowEvent::MouseWheel { delta, .. } => {
                let scrolled = self.pointer.is_some_and(|pointer| {
                    self.ui
                        .wheel(&self.sim.world, pointer, wheel_pixels(delta))
                        .apply(&mut self.sim.world)
                });
                if !scrolled && !tool_in_hand(&self.sim.scripts, &self.sim.world) {
                    self.zoom += wheel_notches(delta);
                }
                self.input.push(InputEvent {
                    kind: InputKind::Wheel {
                        position: self.pointer.unwrap_or_default(),
                        notches: wheel_notches(delta),
                    },
                    processed: scrolled,
                });
            }
            // Fingers wait for the frame, which gives each to the game's
            // GUI or the touch controls (`process_touches`). A touch on a
            // computer's screen brings the touch controls out.
            WindowEvent::Touch(touch) => {
                self.touch_screen = true;
                if let InputKind::Touch {
                    id,
                    state,
                    position,
                } = input::touch(&touch)
                {
                    follow_finger(&mut self.fingers, id, state, position);
                    self.touches.push((id, state, position));
                }
            }
            // A web page's tab hidden (or its canvas scrolled out of
            // view): as a phone app sent to the background, the game
            // waits, and its saves are written for the page to keep.
            #[cfg(target_arch = "wasm32")]
            WindowEvent::Occluded(hidden) => {
                if hidden {
                    self.go_to_background();
                } else {
                    self.come_back();
                }
            }
            WindowEvent::Focused(true) => {
                self.focused = true;
                // Locked again, if a script asked for it.
                self.mouse = (MouseBehavior::Default, true);
            }
            // Key releases aren't reported while another window has focus,
            // so let go of everything to avoid the camera drifting on its own.
            WindowEvent::Focused(false) => {
                self.focused = false;
                self.let_go_of_fingers();
                self.release_game_keys();
                if let Some(window) = &self.window {
                    capture_mouse(window, false);
                }
                self.ui_mouse_events.push(false);
                if std::mem::take(&mut self.touch_mouse_down) {
                    let at = self.pointer.unwrap_or_default();
                    self.touches
                        .push((0, axcenity_core::UserInputState::End, at));
                }
            }
            // One frame: the host's input first, then the shared schedule
            // (`axcenity_sim`, docs/architecture/frame-loop.md), then render.
            // In a headset the frames come from its runtime (`vr_frame`),
            // not from the window's display.
            WindowEvent::RedrawRequested if self.vr.is_some() => {}
            // In the background the game stands still (`go_to_background`).
            WindowEvent::RedrawRequested if self.backgrounded => {}
            WindowEvent::RedrawRequested => {
                // The display asks for a frame: the window is seen.
                self.unseen = false;
                self.frame(event_loop);
                self.show_keyboard_for_typing();
                self.soak_suspend(event_loop);
            }
            _ => {}
        }
    }

    /// Raw mouse movement, reported even when the cursor is held still.
    /// Scripts hear it (`GetMouseDelta`) while the window has focus; it
    /// turns the camera while the right button is held, and always while
    /// a third-person camera is zoomed in to the eyes.
    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        let DeviceEvent::MouseMotion { delta: (dx, dy) } = event else {
            return;
        };
        if !self.focused {
            return;
        }
        let (dx, dy) = (dx as f32, dy as f32);
        self.input.add_motion(dx, dy);
        let eyes = self.sim.characters.zoomed_to_eyes(&self.sim.world);
        if (self.looking || eyes) && !self.sim.scripts.camera_scripted() {
            if self.sim.characters.view(&self.sim.world).is_some() {
                self.look_dx += dx;
                self.look_dy += dy;
            } else {
                self.camera.look(dx, dy);
            }
        }
    }

    /// Called once all pending events are handled: ask for the next frame.
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // iOS shows the window only once it's in the app's scene, which
        // UIKit connects a moment after launching (`ios_scene.rs`).
        #[cfg(target_os = "ios")]
        if !self.in_scene
            && let Some(window) = &self.window
        {
            self.in_scene = crate::ios_scene::place(window);
        }
        // UIKit settles the safe area after the window's layout, and turns
        // it with the phone without a `Resized` every time, so it's read
        // each turn (a few cheap UIKit calls) once the window is in its
        // scene, where it means something.
        #[cfg(target_os = "ios")]
        if self.in_scene {
            self.update_safe_area();
        }
        if !self.take_started(event_loop) {
            event_loop.set_control_flow(ControlFlow::WaitUntil(Instant::now() + STARTING_CHECK));
            return;
        }
        // Nothing steps in the background, until the app comes back.
        if self.backgrounded {
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        if self.vr.is_some() {
            return self.vr_frame(event_loop);
        }
        let (Some(window), Some(renderer)) = (&self.window, &self.renderer) else {
            return;
        };
        // A frame that was shown is paced by showing it: the next comes
        // as a redraw event (at once, or under Wayland when the display
        // has shown the last, if that's waited for), and the loop sleeps
        // until then. A window that can't show frames paces nothing, so
        // its frames are spaced out here (`next_frame`).
        let now = Instant::now();
        let waiting = Waiting {
            last_started: self.last_frame,
            hidden: renderer.hidden(),
            unseen: self.unseen,
            asked_at: self.redraw_asked_at,
        };
        match next_frame(now, waiting) {
            NextFrame::Redraw { give_up } => {
                self.redraw_asked_at.get_or_insert(now);
                window.request_redraw();
                event_loop.set_control_flow(ControlFlow::WaitUntil(give_up));
            }
            NextFrame::Sleep(until) => {
                event_loop.set_control_flow(ControlFlow::WaitUntil(until));
            }
            NextFrame::StepUnseen => {
                // A redraw stays asked for: when the window is shown
                // again it comes, and frames are drawn as before.
                window.request_redraw();
                self.unseen = true;
                self.frame(event_loop);
                event_loop.set_control_flow(ControlFlow::WaitUntil(now + HIDDEN_FRAME));
            }
        }
    }
}

impl App {
    /// The next frame of a game played in a VR headset (`--vr`). The
    /// headset's runtime paces it: beginning its frame waits until the
    /// runtime wants one, so the loop comes straight back here
    /// (`ControlFlow::Poll`), where a window's frames wait for a redraw.
    /// While the headset isn't showing the game (it hasn't started, or is
    /// shutting down) the game steps undrawn, as behind a hidden window.
    fn vr_frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() || self.renderer.is_none() {
            return;
        }
        let Some(vr) = &mut self.vr else {
            return;
        };
        let began = vr.begin();
        // A hand aimed at the screen UI's panel is the pointer, and its
        // trigger clicks what it's on (`vr/panel.rs`).
        let ui = vr.ui_input(self.sim.scripts.menu_open(), self.pointer_on_control);
        // The controllers, as the game's gamepad: read with the frame the
        // headset just began, or let go when it began none.
        let events = vr.input_events();
        self.input.add_pad_events(events);
        // The mouse points again once no hand does.
        if ui.pointer.is_some() || self.vr_pointed {
            self.pointer = ui.pointer;
        }
        self.vr_pointed = ui.pointer.is_some();
        self.ui_mouse_events.extend(ui.clicks);
        if ui.scroll != 0.0
            && let Some(pointer) = ui.pointer
        {
            self.ui
                .wheel(&self.sim.world, pointer, [0.0, ui.scroll])
                .apply(&mut self.sim.world);
        }
        match began {
            Ok(vr::Step::Frame) => {
                self.unseen = false;
                self.frame(event_loop);
                event_loop.set_control_flow(ControlFlow::Poll);
            }
            Ok(vr::Step::Idle) => {
                let now = Instant::now();
                let due = self.last_frame.map(|started| started + HIDDEN_FRAME);
                match due.filter(|due| *due > now) {
                    Some(due) => event_loop.set_control_flow(ControlFlow::WaitUntil(due)),
                    None => {
                        // Stepped, not shown.
                        self.unseen = true;
                        self.frame(event_loop);
                        event_loop.set_control_flow(ControlFlow::WaitUntil(now + HIDDEN_FRAME));
                    }
                }
            }
            Ok(vr::Step::Ended) => event_loop.exit(),
            Err(err) => self.fail(event_loop, err),
        }
    }

    /// `AXCENITY_TEST_SUSPEND_EVERY` ([`suspend_every`]): after every so
    /// many frames shown, the same `suspended` and `resumed` a phone sends.
    fn soak_suspend(&mut self, event_loop: &ActiveEventLoop) {
        let Some(every) =
            suspend_every(std::env::var("AXCENITY_TEST_SUSPEND_EVERY").ok().as_deref())
        else {
            return;
        };
        let Some(renderer) = &self.renderer else {
            return;
        };
        // The frame count last soaked at: a frame that isn't shown keeps the
        // count, and mustn't soak again.
        static SOAKED_AT: AtomicU32 = AtomicU32::new(0);
        let shown = renderer.frames_drawn();
        if shown == 0 || shown % every != 0 || SOAKED_AT.swap(shown, Ordering::Relaxed) == shown {
            return;
        }
        log::info!("AXCENITY_TEST_SUSPEND_EVERY: suspending and resuming after frame {shown}");
        self.suspended(event_loop);
        self.resumed(event_loop);
    }
}

impl App {
    /// The app went to the background (Android and iOS, and the suspend
    /// soak): the game stands still until it comes back, so its world is
    /// as it was left; its sound is silenced; the fingers and keys held
    /// are let go of; and the players' saved data and the pipeline cache
    /// are written now, in case the system ends the app while it's away.
    pub(crate) fn go_to_background(&mut self) {
        if self.backgrounded {
            return;
        }
        self.backgrounded = true;
        self.let_go_of_fingers();
        self.release_game_keys();
        self.audio.set_silenced(true);
        let flushed = self.sim.scripts.saves_mut().flush_players();
        if let Err(err) = flushed {
            log::warn!("could not save the players' data on going to the background: {err}");
        }
        // A phone may close a backgrounded app without telling it, so the
        // pipelines it has compiled are kept now.
        if let Some(renderer) = &mut self.renderer {
            renderer.save_pipeline_cache();
        }
        log::info!("the app went to the background: the game waits");
    }

    /// Back from the background: the game goes on from where it stood,
    /// its time away not counted as a frame, and is heard again.
    pub(crate) fn come_back(&mut self) {
        if !self.backgrounded {
            return;
        }
        self.backgrounded = false;
        self.last_frame = None;
        self.audio.set_silenced(false);
        self.update_safe_area();
        log::info!("the app came back: the game goes on");
    }

    /// Lets go of every finger on the screen: a `Cancel` for each, which
    /// the game's GUI, the touch controls and scripts hear in the next
    /// frame (`process_touches`).
    fn let_go_of_fingers(&mut self) {
        for (id, at) in std::mem::take(&mut self.fingers) {
            self.touches.push((id, UserInputState::Cancel, at));
        }
    }

    /// Asks the phone host what its system bars and notch cover
    /// ([`Launch::safe_area`]; on iOS winit says, `ios_safe_area`) and
    /// keeps the touch controls, and game GUIs whose `ScreenInsets` is
    /// `DeviceSafeInsets`, clear of it.
    pub(crate) fn update_safe_area(&mut self) {
        let insets = match &mut self.safe_area {
            Some(ask) => ask(),
            None => self.window.as_deref().and_then(ios_safe_area),
        };
        if let Some(insets) = insets {
            self.input.touch.set_safe_area(insets);
            // Game GUIs with `DeviceSafeInsets` keep inside them too.
            let ui_insets = self.ui_safe_insets();
            self.ui.set_safe_insets(ui_insets);
        }
        #[cfg(target_os = "ios")]
        if insets != self.logged_safe_area
            && let Some(window) = &self.window
        {
            self.logged_safe_area = insets;
            log::info!(
                "window {:?} at scale {}, safe area {insets:?} (left, top, right, bottom)",
                window.outer_size(),
                window.scale_factor()
            );
        }
    }

    /// On a phone or tablet the on-screen keyboard shows while a TextBox
    /// has focus, and hides when it loses it. (Desktop typing doesn't go
    /// through the system's input method, so it isn't turned on there.)
    fn show_keyboard_for_typing(&mut self) {
        let wanted = touch::touch_screen() && self.text_focus.is_some();
        if wanted != self.keyboard_shown {
            self.keyboard_shown = wanted;
            if let Some(window) = &self.window {
                window.set_ime_allowed(wanted);
            }
        }
    }

    /// The game's own name: what a headset's menus show, and the start
    /// of the window's title.
    fn game_name(&self) -> &str {
        let name = self.title.strip_suffix(" - Axcenity Player");
        name.unwrap_or(&self.title)
    }

    /// Starts the renderer a second time, in place of a start that asked
    /// for a VR headset and got none: in the window ([`VrStart::Window`],
    /// a game whose VR is Optional), or asking for the headset again (a
    /// game whose VR is Required).
    fn start_again(&mut self, event_loop: &ActiveEventLoop, start: VrStart) {
        let (Some(window), Some(settings)) = (self.window.clone(), self.chooser.clone()) else {
            return;
        };
        let was = self.starting.take();
        let again = match start {
            VrStart::Window => {
                window.set_title(&self.title);
                Starting::begin(&window, settings)
            }
            start => {
                let game = self.game_name().to_owned();
                Starting::begin_in_headset(window, game, settings, start)
            }
        };
        match again {
            Ok(mut starting) => {
                // Android and iOS: what happened to the surface meanwhile.
                if let Some(was) = was {
                    starting.surface_lost = was.surface_lost;
                    starting.back = was.back;
                }
                self.starting = Some(starting);
            }
            Err(err) => self.fail(event_loop, err),
        }
    }

    /// Takes the renderer `Starting` made, if it's ready, and sets it up
    /// for the game. True once there's no renderer still being made.
    fn take_started(&mut self, event_loop: &ActiveEventLoop) -> bool {
        let Some(starting) = &mut self.starting else {
            return true;
        };
        // A game that needs a headset asks for it again after a rest.
        if let Some(at) = starting.again_at {
            if Instant::now() >= at {
                self.start_again(event_loop, self.vr_start);
            }
            return false;
        }
        let Some(made) = starting.ready() else {
            // A game that only prefers a headset has waited long enough
            // for one, unless it answered this moment.
            let gave_up = starting.asking.as_ref().is_some_and(|asking| {
                asking.start == VrStart::IfThere
                    && asking.since.elapsed() >= OPTIONAL_WAIT
                    && asking.claim.window_takes()
            });
            if gave_up {
                log::info!(
                    "no VR headset answered in {} s: playing in the window (--vr waits for one)",
                    OPTIONAL_WAIT.as_secs()
                );
                self.start_again(event_loop, VrStart::Window);
            }
            return false;
        };
        let (surface_lost, back) = (starting.surface_lost, starting.back);
        // No headset for a game that asked for one by its own setting.
        match (&made, starting.asking.as_ref().map(|asking| asking.start)) {
            (Err(err), Some(VrStart::IfThere)) => {
                log::info!("playing in the window: {err:#}");
                self.start_again(event_loop, VrStart::Window);
                return false;
            }
            (Err(err), Some(VrStart::Waits)) => {
                let why = format!("{err:#}");
                // Said once, and again when the reason changes: the game
                // may wait a long while.
                if self.vr_waits_for.as_deref() != Some(why.as_str()) {
                    log::warn!(
                        "this game is made for a VR headset and found none ({why}); asking \
                         again every {} s. --no-vr plays it in the window",
                        ASK_AGAIN.as_secs()
                    );
                    self.vr_waits_for = Some(why.clone());
                }
                starting.again_at = Some(Instant::now() + ASK_AGAIN);
                let title = waiting_title(self.game_name(), Some(&why));
                if let Some(window) = &self.window {
                    window.set_title(&title);
                }
                return false;
            }
            _ => {}
        }
        self.starting = None;
        let (mut renderer, settings) = match made {
            Ok(made) => {
                self.vr = made.vr;
                if let Some(vr) = &mut self.vr {
                    vr.keep_settings_in(self.data_folder.clone());
                    // The game's scripts see them, and that it's played
                    // in a headset (`UserGameSettings.XRActive`).
                    self.sim.scripts.set_xr(vr.settings(), true);
                }
                // The title said a headset was looked for.
                if let Some(window) = &self.window {
                    window.set_title(&self.title);
                }
                (made.renderer, made.settings)
            }
            Err(err) => {
                self.fail(event_loop, err);
                return true;
            }
        };
        let Some(window) = self.window.clone() else {
            return true;
        };
        // Android and iOS: the surface went away while it was made.
        if surface_lost {
            renderer.release_surface();
            if back {
                let size = drawn_size(&window);
                if let Err(err) = renderer.attach_surface(window.clone(), size.width, size.height) {
                    self.fail(event_loop, err);
                    return true;
                }
            }
        }
        let capabilities = *renderer.capabilities();
        // A LocalScript that changed them while the renderer was made.
        let settings = match self.sim.scripts.take_graphics_change() {
            Some(change) => self
                .script_graphics(change, &capabilities)
                .unwrap_or(settings),
            None => settings,
        };
        if self.bench.is_some() {
            // Frames as fast as they're drawn, each timed on the GPU.
            // Frames as fast as they're drawn, each timed on the
            // GPU. `AXCENITY_VSYNC=on` keeps vertical sync and the
            // display's pacing, to time frames as a player gets them.
            let as_played = bench_as_played(std::env::var("AXCENITY_VSYNC").ok().as_deref());
            renderer.set_vsync(as_played);
            renderer.set_gpu_timing(true);
            if !as_played {
                self.pacer = axcenity_render::FramePacer::free_running();
            }
            // `AXCENITY_BENCH_LATENCY=on` times each frame from its
            // start to its finished picture, and
            // `AXCENITY_FRAMES_AHEAD=unlimited` lets frames queue as
            // deep as the swapchain, to see what the limit of one
            // is worth (`docs/benchmarks.md`).
            renderer.watch_latency(asks_on(
                std::env::var("AXCENITY_BENCH_LATENCY").ok().as_deref(),
            ));
            if std::env::var("AXCENITY_FRAMES_AHEAD").as_deref() == Ok("unlimited") {
                renderer.set_one_frame_ahead(false);
            }
        }
        self.sim.scripts.set_graphics(&settings, &capabilities);
        set_graphics(&mut renderer, &settings, Some(&*window));
        // What the camera turns or cuts away from stays on the GPU
        // while it fits the budgets, so coming back to it doesn't
        // stall a frame uploading it again.
        renderer.set_keep_undrawn(true);
        // A player has no settings screen: the log says what the
        // memory budgets came to on this card.
        let effective = renderer.graphics();
        log::info!(
            "memory budgets: {} MB of textures, {} MB of meshes ({})",
            effective.texture_budget >> 20,
            effective.mesh_budget >> 20,
            match capabilities.video_memory {
                Some(memory) => format!("this card has {} GB", axcenity_render::whole_gib(memory)),
                None => "this card doesn't say how much memory it has".to_owned(),
            },
        );
        // The window may have changed size while the renderer was made,
        // and the `Resized` that said so came while there was none: a web
        // page's canvas has its size only once the page has laid it out
        // (the renderer started at 1 × 1), and an iOS window takes its
        // scene's size half a second in, while the pipelines are built.
        let size = drawn_size(&window);
        if cfg!(target_arch = "wasm32") || renderer.size() != (size.width, size.height) {
            log::info!(
                "the window is {} x {} now (the renderer started at {:?})",
                size.width,
                size.height,
                renderer.size()
            );
            fit_canvas(&window, size);
            renderer.resize(size.width, size.height);
        }
        self.renderer = Some(renderer);
        window.request_redraw();
        true
    }
}

// A test module of the crate's, declared here so the player's root file
// doesn't change (it lives beside this file).
#[cfg(all(test, target_os = "linux"))]
#[path = "surface_tests.rs"]
mod surface_tests;

#[cfg(test)]
mod pacing_tests {
    use super::*;

    #[test]
    fn the_suspend_soak_switch_takes_a_frame_count() {
        assert_eq!(suspend_every(Some("300")), Some(300));
        assert_eq!(suspend_every(Some(" 60 ")), Some(60));
        for off in [None, Some(""), Some("0"), Some("often"), Some("-5")] {
            assert_eq!(suspend_every(off), None, "{off:?}");
        }
    }

    #[test]
    fn a_paced_frame_counts_work_not_waiting() {
        let ms = Duration::from_millis;
        // 20 ms of steps, 6 of them blocked handing the picture over, 5 of
        // those waiting for the frame before last on the GPU.
        let frame = paced(0.025, ms(20), ms(6), ms(5));
        assert_eq!(frame.cpu, ms(14));
        assert_eq!(frame.interval, Duration::from_secs_f32(0.025));
        assert!(frame.waited_for_gpu);
        // Asking about a frame that had finished isn't waiting for it.
        assert!(!paced(0.025, ms(20), ms(1), Duration::from_micros(20)).waited_for_gpu);
        // The first frame has no frame before it.
        assert_eq!(paced(0.0, ms(3), ms(5), ms(0)).cpu, Duration::ZERO);
    }

    fn shown(now: Instant) -> Waiting {
        Waiting {
            last_started: Some(now - Duration::from_millis(5)),
            hidden: false,
            unseen: false,
            asked_at: None,
        }
    }

    #[test]
    fn the_displays_refresh_is_asked_for_again_as_frames_go_by() {
        // Under Wayland a new window isn't on a display yet, so the first
        // answer is "unknown" (taken as 60 Hz): frames 17 to 25 ms long on
        // a 240 Hz display then never counted as missing its refresh.
        assert!(asks_refresh_on(0));
        assert_eq!(
            (1..=REFRESH_ASKED_EVERY * 3)
                .filter(|frame| asks_refresh_on(*frame))
                .collect::<Vec<u64>>(),
            [
                REFRESH_ASKED_EVERY,
                REFRESH_ASKED_EVERY * 2,
                REFRESH_ASKED_EVERY * 3
            ]
        );
        // Often enough to know within a second at any frame rate a game
        // is played at, seldom enough to cost nothing.
        assert!((10..=120).contains(&REFRESH_ASKED_EVERY));
        // What knowing it changes: 22 ms from frame to frame is no miss
        // at an assumed 60 Hz, and a miss five times over at 240.
        let mut pacer = axcenity_render::FramePacer::new(None);
        let frame = paced(
            0.022,
            Duration::from_millis(10),
            Duration::ZERO,
            Duration::ZERO,
        );
        for _ in 0..100 {
            pacer.frame(frame);
        }
        assert!(pacer.waits_for_display());
        pacer.set_refresh(Some(Duration::from_secs_f64(1.0 / 240.0)));
        for _ in 0..8 {
            pacer.frame(frame);
        }
        assert!(!pacer.waits_for_display());
    }

    #[test]
    fn a_shown_frame_is_followed_by_a_redraw_waited_for_as_an_event() {
        let now = Instant::now();
        // Nothing turns over meanwhile; a quarter of a second without an
        // answer and the window counts as hidden.
        assert_eq!(
            next_frame(now, shown(now)),
            NextFrame::Redraw {
                give_up: now + REDRAW_OVERDUE
            }
        );
        // Still waiting for the same redraw a little later: same deadline.
        let asked = Waiting {
            asked_at: Some(now),
            ..shown(now)
        };
        assert_eq!(
            next_frame(now + Duration::from_millis(100), asked),
            NextFrame::Redraw {
                give_up: now + REDRAW_OVERDUE
            }
        );
        // The very first frame, before any has started.
        let first = Waiting {
            last_started: None,
            ..shown(now)
        };
        assert!(matches!(next_frame(now, first), NextFrame::Redraw { .. }));
    }

    #[test]
    fn a_redraw_that_never_comes_does_not_stop_the_game() {
        // Under Wayland a minimized window is never asked to draw.
        let now = Instant::now();
        let asked = Waiting {
            asked_at: Some(now),
            ..shown(now)
        };
        assert_eq!(
            next_frame(now + REDRAW_OVERDUE, asked),
            NextFrame::StepUnseen
        );
        // From then on a frame every thirtieth of a second, undrawn,
        // sleeping in between, until a redraw comes.
        let stepped = now + REDRAW_OVERDUE;
        let unseen = Waiting {
            last_started: Some(stepped),
            hidden: false,
            unseen: true,
            asked_at: None,
        };
        assert_eq!(
            next_frame(stepped + Duration::from_millis(1), unseen),
            NextFrame::Sleep(stepped + HIDDEN_FRAME)
        );
        assert_eq!(
            next_frame(stepped + HIDDEN_FRAME, unseen),
            NextFrame::StepUnseen
        );
    }

    #[test]
    fn a_frame_the_window_could_not_show_spaces_out_the_next() {
        // Minimized on Windows, covered on macOS: the redraw comes at
        // once and the frame is skipped, so nothing else would pace it.
        let now = Instant::now();
        let hidden = Waiting {
            hidden: true,
            ..shown(now)
        };
        let started = hidden.last_started.unwrap();
        assert_eq!(
            next_frame(now, hidden),
            NextFrame::Sleep(started + HIDDEN_FRAME)
        );
        // Its turn come, it's asked for as usual (and shown, if the
        // window is back).
        assert!(matches!(
            next_frame(started + HIDDEN_FRAME, hidden),
            NextFrame::Redraw { .. }
        ));
        // Thirty a second: enough for a hosted game to keep serving.
        assert!(HIDDEN_FRAME >= Duration::from_millis(30));
        assert!(HIDDEN_FRAME <= Duration::from_millis(40));
    }

    #[test]
    fn a_bench_keeps_vertical_sync_only_when_asked() {
        assert!(!bench_as_played(None));
        assert!(!bench_as_played(Some("off")));
        assert!(bench_as_played(Some("on")));
        assert!(bench_as_played(Some(" On ")));
        assert!(bench_as_played(Some("1")));
    }
}
