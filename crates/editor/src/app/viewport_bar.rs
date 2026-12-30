//! The viewport bar: a translucent pill at the top left of the Scene View
//! with the toggles people reach for while building, where their eyes
//! already are: the flying speed, teleport bookmarks (`app/bookmarks.rs`),
//! Move snapping to the grid, Shaded or Wireframe, and how fast the
//! viewport draws (frames a second and draw calls). Viewport > Viewport
//! Bar hides it.

use axcenity_locale::{tr, tr_args};
use std::time::{Duration, Instant};

use eframe::egui;

use super::EditorApp;
use crate::profiler::RenderCost;
use crate::theme::{self, icons};
use crate::viewport::{ViewMode, paper};
use axcenity_render::{CpuSection, DebugView, FramePass, SHADOW_CASCADE_COUNT};

/// How tall the bar is, in points; the legend and tool panels under it start below.
pub(crate) const HEIGHT: f32 = 32.0;
/// Its distance from the viewport's edges.
const MARGIN: f32 = 8.0;
/// Narrower than this, the viewport is left clear.
const MIN_VIEWPORT_WIDTH: f32 = 340.0;
/// Smoothing weight for frame timings (exponential moving average).
const SMOOTHING: f32 = 0.12;
/// Frames further apart than this weren't drawn one after another: the
/// editor rested between them, and the gap says nothing about its speed.
const REST: Duration = Duration::from_millis(250);
/// How often the frame log prints a line (`AXCENITY_FRAME_LOG`).
const LOG_EVERY: Duration = Duration::from_secs(2);

/// Why the last frame came when it did, which the frame rate alone can't
/// say: a rate the editor holds isn't the scene's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Pace {
    /// As soon as it was ready.
    #[default]
    Free,
    /// Ready sooner, and held to the frame rate limit someone chose, this
    /// many a second (`EditorApp::pace_frame`).
    Held(u32),
}

/// What the bar measures from each rendered viewport frame.
///
/// The frame rate is the rate frames are shown at: the time from one
/// viewport frame to the next while they come one after another. It used
/// to be worked out from the viewport's CPU and GPU times
/// (`1000 / max(cpu, gpu)`), which is what a renderer whose CPU and GPU
/// work fully overlap could reach and leaves out the rest of the editor's
/// frame: it read 41 where 24 frames a second were shown. Those times are
/// in the tooltip, as what the frame is made of.
#[derive(Default)]
pub(super) struct ViewportBar {
    /// When the last viewport frame was recorded.
    last_frame: Option<Instant>,
    /// Smoothed time from one frame to the next, in milliseconds.
    shown_ms: Option<f32>,
    /// Smoothed CPU time (viewport draw list + render submission + Play step), in ms.
    cpu_ms: f32,
    /// Smoothed GPU render time from hardware timestamps, in ms, when available.
    gpu_ms: Option<f32>,
    /// Smoothed CPU time of the whole editor frame (panels and viewport), in ms.
    editor_ms: Option<f32>,
    /// True once at least one rendered frame has been recorded.
    has_sample: bool,
    /// The frames since the frame log's last line.
    log: Option<LogWindow>,
    /// How long the viewport's last frame waited for an earlier one's GPU
    /// work, until [`ViewportBar::take_gpu_wait`] asks.
    gpu_wait: Duration,
    /// The viewport's size in pixels, as last drawn, for the frame log.
    pixels: (u32, u32),
    /// Why the last frame came when it did.
    pace: Pace,
    /// The share of late frames that were held or on demand, smoothed, so
    /// the bar's note doesn't flicker while frames straddle the grid.
    paced_share: f32,
}

/// What the frame log adds up between two of its lines.
struct LogWindow {
    since: Instant,
    frames: u32,
    cpu_ms: f32,
    play_ms: f32,
    gpu_ms: f32,
    gpu_frames: u32,
    /// The viewport's drawing, section by section (`CpuSection::ALL`).
    sections_ms: [f32; CpuSection::COUNT],
    /// The GPU's time by pass (`FramePass::ALL`) and by sun cascade, summed
    /// over the frames that had a reading; a pass or cascade a frame didn't
    /// draw adds nothing, so a far cascade drawn one frame in eight shows
    /// as an eighth of its time.
    passes_ms: [f32; FramePass::COUNT],
    cascades_ms: [f32; SHADOW_CASCADE_COUNT],
    /// The newest frame's counts: items drawn, draw calls, and the items
    /// in the ray traced scene.
    counts: (u32, u32, u32),
    /// The newest frame's ray traced GI batch and software scene.
    gi: axcenity_render::GiStats,
}

impl LogWindow {
    fn starting(since: Instant) -> Self {
        Self {
            since,
            frames: 0,
            cpu_ms: 0.0,
            play_ms: 0.0,
            gpu_ms: 0.0,
            gpu_frames: 0,
            sections_ms: [0.0; CpuSection::COUNT],
            passes_ms: [0.0; FramePass::COUNT],
            cascades_ms: [0.0; SHADOW_CASCADE_COUNT],
            counts: (0, 0, 0),
            gi: axcenity_render::GiStats::default(),
        }
    }
}

fn smooth(value: &mut f32, new: f32) {
    *value += (new - *value) * SMOOTHING;
}

impl ViewportBar {
    /// Records a viewport frame drawn at `now`: when it came, and the CPU
    /// and GPU work in it.
    fn record(&mut self, render: Option<RenderCost>, play_cpu: Duration, now: Instant) {
        let Some(render) = render else {
            return;
        };
        if let Some(last) = self.last_frame.replace(now) {
            let between = now.saturating_duration_since(last);
            if between <= REST {
                let ms = between.as_secs_f32() * 1000.0;
                match &mut self.shown_ms {
                    Some(shown) => smooth(shown, ms),
                    None => self.shown_ms = Some(ms),
                }
            }
        }
        self.gpu_wait = render.stats.gpu_wait;
        let render_ms = render.cpu.as_secs_f32() * 1000.0;
        let play_ms = play_cpu.as_secs_f32() * 1000.0;
        let cpu_ms = render_ms + play_ms;
        let gpu_ms = render.stats.gpu_time.map(|t| t.as_secs_f32() * 1000.0);
        match self.log.as_mut() {
            Some(log) => {
                log.frames += 1;
                log.cpu_ms += render_ms;
                log.play_ms += play_ms;
                if let Some(gpu) = gpu_ms {
                    log.gpu_ms += gpu;
                    log.gpu_frames += 1;
                    let ms =
                        |time: Option<Duration>| time.map_or(0.0, |t| t.as_secs_f32() * 1000.0);
                    for (sum, time) in log.passes_ms.iter_mut().zip(render.stats.pass_times) {
                        *sum += ms(time);
                    }
                    for (sum, time) in log.cascades_ms.iter_mut().zip(render.stats.cascade_times) {
                        *sum += ms(time);
                    }
                }
                log.counts = (
                    render.stats.items_drawn,
                    render.stats.draw_calls,
                    render.stats.ray_tracing.instances,
                );
                log.gi = render.stats.gi;
                for (sum, time) in log.sections_ms.iter_mut().zip(render.stats.cpu_times) {
                    *sum += time.as_secs_f32() * 1000.0;
                }
            }
            None => self.log = Some(LogWindow::starting(now)),
        }
        if !self.has_sample {
            self.cpu_ms = cpu_ms;
            self.gpu_ms = gpu_ms;
            self.has_sample = true;
            return;
        }
        smooth(&mut self.cpu_ms, cpu_ms);
        if let Some(gpu) = gpu_ms {
            match &mut self.gpu_ms {
                Some(smoothed) => smooth(smoothed, gpu),
                None => self.gpu_ms = Some(gpu),
            }
        }
    }

    /// Notes how long the whole editor frame took on the CPU: every panel
    /// and the viewport, without the wait to present it.
    pub(super) fn note_editor_frame(&mut self, cpu: Duration) {
        let ms = cpu.as_secs_f32() * 1000.0;
        match &mut self.editor_ms {
            Some(smoothed) => smooth(smoothed, ms),
            None => self.editor_ms = Some(ms),
        }
    }

    /// How long the viewport frame recorded since the last call waited for
    /// an earlier frame's GPU work: zero if none was drawn.
    pub(super) fn take_gpu_wait(&mut self) -> Duration {
        std::mem::take(&mut self.gpu_wait)
    }

    /// Notes why the frame just built comes when it does.
    pub(super) fn note_pace(&mut self, pace: Pace) {
        let paced = if pace == Pace::Free { 0.0 } else { 1.0 };
        smooth(&mut self.paced_share, paced);
        // The kind of the last frame that wasn't free: what the note says.
        if pace != Pace::Free || self.paced_share < 0.05 {
            self.pace = pace;
        }
    }

    /// What holds the frame rate, if most late frames were held.
    pub(super) fn held_by(&self) -> Pace {
        if self.paced_share > 0.5 {
            self.pace
        } else {
            Pace::Free
        }
    }

    /// The slower of the editor's CPU frame and the GPU's: what one frame
    /// takes when nothing holds it and the two work at once.
    fn work_ms(&self) -> f32 {
        let cpu = self.editor_ms.unwrap_or(self.cpu_ms).max(self.cpu_ms);
        cpu.max(self.gpu_ms.unwrap_or(0.0))
    }

    /// Frames a second as shown, once two frames came one after another.
    fn fps(&self) -> Option<f32> {
        self.shown_ms.filter(|ms| *ms > 0.0).map(|ms| 1000.0 / ms)
    }

    /// The frame rate as the bar shows it.
    fn fps_text(&self) -> String {
        let note = match self.held_by() {
            Pace::Free => "",
            Pace::Held(_) => tr(" (held)"),
        };
        match self.fps() {
            Some(fps) => format!("{fps:.0} FPS{note}"),
            None => tr("– FPS").to_owned(),
        }
    }

    /// Hover tooltip: the rate, what the frame is made of, and the
    /// editor's pacing.
    fn fps_tooltip(&self, steady_hz: u32) -> String {
        let pace = if steady_hz > 0 {
            tr_args(
                " While you work, the editor holds frames to the {steady_hz} Hz limit you chose \
                 (Settings > Accessibility > Frame rate limit); scenery that moves on its own is \
                 drawn as fast as it can be while you don't.",
                &[("steady_hz", &steady_hz)],
            )
        } else {
            tr(
                " No frame rate limit is set: this is the real rate, at most your display's \
             refresh, and scenery that moves on its own is drawn as fast as it can be.",
            )
            .to_owned()
        };
        let Some(shown) = self.shown_ms else {
            return tr_args(
                "Frames a second as the viewport shows them, and the GPU draw calls of the \
                 last frame (shadows included).{pace} The Profiler has the full figures.",
                &[("pace", &pace)],
            );
        };
        let gpu = match self.gpu_ms {
            Some(gpu) => format!("GPU {gpu:.1} ms"),
            None => tr("GPU time unavailable on this adapter").to_owned(),
        };
        let editor = match self.editor_ms {
            Some(editor) => tr_args(
                ", the whole editor frame {editor} ms on the CPU",
                &[("editor", &format!("{:.1}", editor))],
            ),
            None => String::new(),
        };
        let without = 1000.0 / self.work_ms().max(0.05);
        // What holds the rate goes first, and replaces the general note.
        let (held, pace) = match self.held_by() {
            Pace::Free => (String::new(), pace),
            Pace::Held(hz) => (
                tr_args(
                    " This rate is held to the {hz} Hz limit you chose, not the scene's: \
                     each frame is ready sooner (about {without} a second without it). \
                     Settings > Accessibility > Frame rate limit changes it.",
                    &[("hz", &hz), ("without", &format!("{:.0}", without))],
                ),
                String::new(),
            ),
        };
        tr_args(
            "Frames a second as shown: {shown} ms between frames.{held} The viewport's work \
             in one: CPU {cpu_ms} ms, {gpu}{editor}. The draw calls are the last frame's (shadows \
             included).{pace} The Profiler has the full figures.",
            &[
                ("shown", &format!("{:.1}", shown)),
                ("held", &held),
                ("cpu_ms", &format!("{:.1}", self.cpu_ms)),
                ("gpu", &gpu),
                ("editor", &editor),
                ("pace", &pace),
            ],
        )
    }

    /// The frame log's line for the frames since its last one, once
    /// [`LOG_EVERY`] has passed (`AXCENITY_FRAME_LOG`): how many frames a
    /// second were shown and the mean work in one.
    fn log_line(&mut self, now: Instant) -> Option<String> {
        let log = self.log.as_ref()?;
        let elapsed = now.saturating_duration_since(log.since);
        if elapsed < LOG_EVERY || log.frames == 0 {
            return None;
        }
        let frames = log.frames as f32;
        let gpu = if log.gpu_frames > 0 {
            format!("{:.1} ms", log.gpu_ms / log.gpu_frames as f32)
        } else {
            "untimed".to_owned()
        };
        let editor = self
            .editor_ms
            .map_or("untimed".to_owned(), |ms| format!("{ms:.1} ms"));
        let line = format!(
            "frames: {:.1} a second ({:.1} ms between frames); viewport CPU {:.1} ms, Play \
             {:.1} ms, the whole editor frame {editor}, GPU {gpu}",
            frames / elapsed.as_secs_f32(),
            elapsed.as_secs_f32() * 1000.0 / frames,
            log.cpu_ms / frames,
            log.play_ms / frames,
        );
        // Then where the viewport's drawing went: every section over a
        // twentieth of a millisecond a frame, in the order they run.
        let sections: Vec<String> = CpuSection::ALL
            .into_iter()
            .zip(log.sections_ms)
            .map(|(section, sum)| (section, sum / frames))
            .filter(|(_, ms)| *ms >= 0.05)
            .map(|(section, ms)| format!("{} {ms:.2}", section.name()))
            .collect();
        // Then the GPU's frame by pass and the sun's cascades, as `--bench`
        // prints them, over a twentieth of a millisecond.
        let gpu_frames = log.gpu_frames.max(1) as f32;
        let passes: Vec<String> = FramePass::ALL
            .into_iter()
            .zip(log.passes_ms)
            .map(|(pass, sum)| (pass.label().to_owned(), sum / gpu_frames))
            .chain(
                log.cascades_ms
                    .iter()
                    .enumerate()
                    .map(|(index, sum)| (format!("cascade {}", index + 1), sum / gpu_frames)),
            )
            .filter(|(_, ms)| *ms >= 0.05)
            .map(|(name, ms)| format!("{name} {ms:.2}"))
            .collect();
        let line = if passes.is_empty() {
            line
        } else {
            format!("{line}\n  GPU, ms: {}", passes.join(", "))
        };
        let line = if sections.is_empty() {
            line
        } else {
            let (items, draws, traced) = log.counts;
            let (width, height) = self.pixels;
            format!(
                "{line}\n  drawing, ms: {}\n  {items} items drawn in {draws} draw calls, {traced} traced, at {width} x {height}",
                sections.join(", ")
            )
        };
        // Ray traced GI's batch and, in software, its rays' scene
        // (`docs/rendering/ray-tracing.md`), while it traces.
        let gi = log.gi;
        let line = if gi.traced + gi.relit == 0 {
            line
        } else {
            let ms = |time: Option<Duration>| time.map_or(-1.0, |t| t.as_secs_f32() * 1000.0);
            let scene = if gi.items == 0 {
                String::new()
            } else {
                format!(
                    "; software scene {} items ({} terrain, {} triangles; {} scattered, {} triangles; {} plants left out), {} meshes, {} triangles, {} waiting",
                    gi.items,
                    gi.terrain_items,
                    gi.terrain_triangles,
                    gi.scattered_items,
                    gi.scattered_triangles,
                    gi.small_plants,
                    gi.meshes,
                    gi.triangles,
                    gi.meshes_waiting,
                )
            };
            format!(
                "{line}\n  GI: {} traced, {} relit, batch {:.0}%, trace {:.2} ms, relight {:.2} ms{scene}",
                gi.traced,
                gi.relit,
                gi.scale * 100.0,
                ms(gi.trace_time),
                ms(gi.relight_time),
            )
        };
        self.log = Some(LogWindow::starting(now));
        Some(line)
    }
}

/// Whether `AXCENITY_FRAME_LOG` asks for the frame log: frames drawn one
/// after another whether or not anything changed, and a line every two
/// seconds on standard error with the frame rate as shown and the work in
/// a frame. For timing the editor itself (`docs/benchmarks.md`).
pub(super) fn frame_log_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("AXCENITY_FRAME_LOG").is_some())
}

/// The bar's height and margin, if it's shown over a viewport `width`
/// points wide: what's drawn at the top left under it moves down this far.
pub(crate) fn top_inset(shown: bool, width: f32) -> f32 {
    if shown && width >= MIN_VIEWPORT_WIDTH {
        HEIGHT + MARGIN
    } else {
        0.0
    }
}

/// The viewport area below the viewport bar, where top-left overlays (the
/// view-mode legend, building tool panels) sit without covering the bar.
pub(crate) fn below_bar(rect: egui::Rect, shown: bool) -> egui::Rect {
    let inset = top_inset(shown, rect.width());
    egui::Rect::from_min_max(rect.min + egui::vec2(0.0, inset), rect.max)
}

impl EditorApp {
    /// How tall the strip above the game's picture is in Play, where the
    /// bar goes so it doesn't cover the game's own buttons, for a Scene
    /// view `width` points wide; 0 while editing, in the game's own window
    /// or with the bar hidden.
    pub(super) fn play_bar_strip(&self, width: f32) -> f32 {
        if self.playing() && !self.drawing_game_window {
            top_inset(self.viewport_bar, width)
        } else {
            0.0
        }
    }

    /// Draws the bar over the viewport at `rect`, with the frame timings and
    /// draw calls of the frame just drawn.
    pub(super) fn viewport_bar(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        order: egui::Order,
        render: Option<RenderCost>,
        play_cpu: Duration,
    ) {
        let now = Instant::now();
        let pixels = rect.size() * ctx.pixels_per_point();
        self.viewport_bar_state.pixels = (pixels.x.round() as u32, pixels.y.round() as u32);
        self.viewport_bar_state.record(render, play_cpu, now);
        if frame_log_on()
            && let Some(line) = self.viewport_bar_state.log_line(now)
        {
            eprintln!("{line}");
        }
        let draw_calls = render.map(|cost| cost.stats.draw_calls);
        if top_inset(self.viewport_bar, rect.width()) == 0.0 {
            return;
        }
        if crate::scene_folds::is_folded(ctx, crate::scene_folds::VIEWPORT_BAR) {
            crate::scene_folds::tab(
                ctx,
                crate::scene_folds::Tab {
                    name: crate::scene_folds::VIEWPORT_BAR,
                    icon: theme::icons::SLIDERS_HORIZONTAL,
                    tip: tr("Show the viewport bar: the tools, snapping and camera speed"),
                    at: rect.left_top() + egui::vec2(MARGIN, MARGIN),
                    pivot: egui::Align2::LEFT_TOP,
                    scene: rect,
                    order,
                },
            );
            return;
        }
        let palette = theme::palette(ctx);
        // An area of its own above the viewport, so the viewport doesn't
        // also take the clicks, on the viewport's own order (Background when
        // docked) so tool windows such as Settings always paint over it.
        egui::Area::new(egui::Id::new("viewport bar"))
            .order(order)
            .fixed_pos(rect.left_top() + egui::vec2(MARGIN, MARGIN))
            .constrain_to(rect)
            .interactable(true)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(palette.elevated.gamma_multiply(0.86))
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .corner_radius((HEIGHT / 2.0) as u8)
                    .inner_margin(egui::Margin::symmetric(8, 2))
                    .show(ui, |ui| {
                        ui.set_height(HEIGHT - 6.0);
                        ui.horizontal_centered(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            ui.spacing_mut().interact_size.y = HEIGHT - 10.0;
                            self.viewport_bar_items(ui, draw_calls);
                            ui.add(egui::Separator::default().vertical().spacing(8.0));
                            crate::scene_folds::fold_button(
                                ui,
                                crate::scene_folds::VIEWPORT_BAR,
                                tr("Fold this bar away"),
                            );
                        });
                    });
            });
    }

    fn viewport_bar_items(&mut self, ui: &mut egui::Ui, draw_calls: Option<u32>) {
        let palette = theme::palette(ui.ctx());
        let divider = |ui: &mut egui::Ui| {
            ui.add(egui::Separator::default().vertical().spacing(8.0));
        };

        // Select, Move, Resize, Rotate and Transform, in every mode (layout
        // A, 2026-12-29: they were only on the Create tab's ribbon).
        for tool in crate::gizmo::Tool::TRANSFORM {
            let hint = match tool.key() {
                Some(key) if tool == crate::gizmo::Tool::Select => {
                    tr_args("Select tool ({key})", &[("key", &key.name())])
                }
                Some(key) => tr_args(
                    "{tool} tool ({key}). Click again to go back to Select.",
                    &[("tool", &tool.label()), ("key", &key.name())],
                ),
                None => tool.label().to_owned(),
            };
            if tool_button(ui, tool, &hint, self.tool_lit(tool)).clicked() {
                self.toggle_tool(tool);
            }
        }
        // Edit Pivot and Reset Pivot, behind a caret beside the tools (the
        // Create tab's Pivot group before 2026-12-29).
        self.pivot_menu(ui);
        divider(ui);

        // Box Select and what a box picks up (`viewport/box_filter.rs`).
        self.box_select_buttons(ui);
        divider(ui);

        // Snap: on or off, the grid step beside it, and every other
        // snapping switch in its popup (the ribbon's Snapping group before
        // 2026-12-29).
        self.snap_buttons(ui);
        divider(ui);

        // The flying speed, which Shift+wheel also changes.
        ui.label(egui::RichText::new(icons::VIDEO_CAMERA).color(palette.text_secondary))
            .on_hover_text(tr("Camera speed"));
        let mut speed = self.viewport.camera_speed();
        let drag = ui
            .add(
                egui::DragValue::new(&mut speed)
                    .range(1.0..=500.0)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix(" units/s"),
            )
            .on_hover_text(tr(
                "How fast the camera flies, in units a second. Drag or type; Shift+wheel in \
                 the viewport changes it too.",
            ));
        if drag.changed() {
            self.viewport.set_camera_speed(speed);
        }
        // Teleport bookmarks: places to jump the view to (`app/bookmarks.rs`).
        self.bookmarks_button(ui);
        divider(ui);

        // Shaded, Wireframe or Sketch, and straight verticals, behind one
        // button showing the look picked (2026-12-29: four buttons were
        // one setting); the other modes are in Viewport > View Mode.
        self.look_button(ui);
        // The sketch's paper, beside it while Sketch is on.
        if self.view_mode == ViewMode::Debug(DebugView::Sketch) {
            paper::menu(ui, &mut self.viewport.sketch_paper);
        }
        divider(ui);

        // How fast it draws.
        let calls = draw_calls.map_or("–".to_owned(), |calls| calls.to_string());
        let text = tr_args(
            "{fps_text}  ·  {calls} draws",
            &[
                ("fps_text", &self.viewport_bar_state.fps_text()),
                ("calls", &calls),
            ],
        );
        ui.label(
            egui::RichText::new(text)
                .size(theme::type_scale::SMALL)
                .color(palette.text_secondary),
        )
        .on_hover_text(
            self.viewport_bar_state
                .fps_tooltip(self.appearance.steady_hz),
        );
        // A debug build's frame rate isn't the engine's: say so where it's read.
        if debug_build() {
            ui.label(
                egui::RichText::new(tr("Debug build"))
                    .size(theme::type_scale::SMALL)
                    .color(palette.warning),
            )
            .on_hover_text(tr(
                "This editor is a debug build (cargo run without --release): its own code \
                 runs unoptimized, so it draws slower than the engine does. For the full \
                 frame rate, start it with: cargo run --release -p axcenity-editor",
            ));
        }
    }
}

/// Whether this editor was built without optimizations (`cargo run`
/// without `--release`), whose frame rate the Scene view bar mustn't let
/// pass for the engine's (2026-12-29: the owner's 40 fps came from one).
/// Tests leave the tag out, so their pictures match a release editor's.
fn debug_build() -> bool {
    cfg!(debug_assertions) && !cfg!(test)
}

impl EditorApp {
    /// The Scene View bar's look button: its icon is the look picked
    /// (Shaded, Wireframe or Sketch), and its menu picks another and turns
    /// straight verticals on or off.
    fn look_button(&mut self, ui: &mut egui::Ui) {
        let wireframe = ViewMode::Debug(DebugView::Wireframe);
        let sketch = ViewMode::Debug(DebugView::Sketch);
        let looks = [
            (
                ViewMode::Lit,
                icons::CUBE,
                tr("Shaded: the scene as the game draws it"),
            ),
            (
                wireframe,
                icons::CUBE_TRANSPARENT,
                tr("Wireframe: every triangle's edges"),
            ),
            (
                sketch,
                icons::PENCIL_LINE,
                tr("Sketch: clay and pen lines on paper, like an architect's drawing"),
            ),
        ];
        let icon = looks
            .iter()
            .find(|(mode, _, _)| *mode == self.view_mode)
            .map_or(icons::EYE, |(_, icon, _)| *icon);
        let tip = tr(
            "How the Scene View draws: Shaded, Wireframe or Sketch, and straight verticals. \
             More view modes are in Viewport › View Mode.",
        );
        let picked = self.view_mode != ViewMode::Lit || self.viewport.straight_verticals;
        let button = crate::widgets::icon_button(ui, icon, tip, picked);
        egui::Popup::menu(&button).show(|ui| {
            for (mode, icon, text) in looks {
                let choice = crate::widgets::menu_choice(
                    self.view_mode == mode,
                    theme::with_icon(icon, text),
                );
                if ui.add(choice).clicked() {
                    self.view_mode = mode;
                    ui.close();
                }
            }
            ui.separator();
            // Two-point perspective, as an architect's camera shifts its
            // lens rather than tilting.
            let upright = crate::widgets::menu_choice(
                self.viewport.straight_verticals,
                theme::with_icon(icons::PERSPECTIVE, tr("Straight verticals")),
            );
            if ui
                .add(upright)
                .on_hover_text(tr(
                    "Straight verticals: upright lines stay upright as you look up or down \
                    (two-point perspective). Looking steeply down, the view tilts as usual.",
                ))
                .clicked()
            {
                self.viewport.straight_verticals = !self.viewport.straight_verticals;
            }
        });
    }

    /// Whether the Scene tool `tool` shows lit: it's the tool picked and no
    /// other tool (Draw Road, a brush, a floor plan tool…) has the mouse,
    /// so the bar and the ribbon never both look picked.
    pub(super) fn tool_lit(&self, tool: crate::gizmo::Tool) -> bool {
        self.tool == tool && !self.tool_armed()
    }

    /// The caret beside the Scene tools: Edit Pivot (lit while on) and
    /// Reset Pivot. The caret is lit while the pivot is being edited.
    fn pivot_menu(&mut self, ui: &mut egui::Ui) {
        let playing = self.playing();
        let caret = crate::widgets::icon_button(
            ui,
            icons::CARET_DOWN,
            tr("Pivot: move or turn the point the tools act around"),
            self.edit_pivot,
        );
        egui::Popup::menu(&caret).show(|ui| {
            let edit = crate::widgets::menu_choice(
                self.edit_pivot,
                theme::with_icon(icons::CROSSHAIR_SIMPLE, tr("Edit Pivot")),
            );
            if ui
                .add_enabled(!playing, edit)
                .on_hover_text(tr(
                    "Move or turn the selected Part's or Model's pivot point without moving \
                     the object, so Move and Rotate act around that point and angle.",
                ))
                .clicked()
            {
                self.edit_pivot = !self.edit_pivot;
                ui.close();
            }
            let has_target =
                crate::viewport::pivot_target(&self.world, &self.selection, self.selected)
                    .is_some();
            let reset = egui::Button::new(theme::with_icon(
                icons::ARROW_COUNTER_CLOCKWISE,
                tr("Reset Pivot"),
            ));
            if ui
                .add_enabled(!playing && has_target, reset)
                .on_hover_text(tr("Put the selected object's pivot back at its center."))
                .clicked()
            {
                self.reset_pivot();
                ui.close();
            }
        });
    }

    /// The Scene View bar's Snap switch (move and rotate steps on or off
    /// together), the move step beside it, and a caret whose popup has
    /// every snapping switch and step (`snapping_grid`).
    fn snap_buttons(&mut self, ui: &mut egui::Ui) {
        let on = self.snap.move_on || self.snap.rotate_on;
        let tip = tr_args(
            "Snap: move and scale in steps of {step} and turn in steps of {angle}°. The \
             arrow beside it has the other snapping switches.",
            &[
                ("step", &self.snap.move_step),
                ("angle", &self.snap.rotate_step),
            ],
        );
        if crate::widgets::icon_button(ui, icons::GRID_FOUR, &tip, on).clicked() {
            self.snap.move_on = !on;
            self.snap.rotate_on = !on;
        }
        let current = f64::from(self.snap.move_step);
        let drag = egui::DragValue::new(&mut self.snap.move_step)
            .range(crate::gizmo::Snap::MIN_MOVE_STEP..=1000.0)
            .speed(0.05)
            .max_decimals(3)
            .suffix(axcenity_editor_kit::lengths::box_suffix());
        axcenity_editor_kit::number_math::add_length_enabled(ui, self.snap.move_on, drag, current)
            .0
            .on_hover_text(tr(
                "The grid step: how far a move or resize goes at a time.",
            ));
        let more = crate::widgets::icon_button(
            ui,
            icons::CARET_DOWN,
            tr("Snapping: steps, surfaces, edges, snap points, joining and collisions"),
            false,
        );
        egui::Popup::menu(&more)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                self.snapping_grid(ui, false);
            });
    }

    /// The Scene View bar's Box Select switch and its filter menu, marked
    /// while the filter leaves something out.
    fn box_select_buttons(&mut self, ui: &mut egui::Ui) {
        let on = self.viewport.box_mode;
        let tip = tr(
            "Box Select: with the Select tool, drag anywhere to draw a box and select what it \
             touches. Off, a drag from empty space still draws one, and Ctrl+Alt+drag always \
             does. Shift adds to the selection, Ctrl takes away.",
        );
        if crate::widgets::icon_button(ui, icons::SELECTION, tip, on).clicked() {
            self.viewport.box_mode = !on;
            if !on {
                self.tool = crate::gizmo::Tool::Select;
            }
        }
        let filter = &self.viewport.box_filter;
        let tip = if filter.narrows() {
            tr_args(
                "What a selection box picks up. {what}",
                &[("what", &filter.summary())],
            )
        } else {
            tr("What a selection box picks up: every kind, touching the box.").to_owned()
        };
        let button = crate::widgets::icon_button(ui, icons::FUNNEL, &tip, filter.narrows());
        egui::Popup::menu(&button)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                crate::viewport::box_filter::menu(ui, &mut self.viewport.box_filter);
            });
    }
}

/// A Scene tool's button on the bar: its metal picture from the ribbon
/// (Move's arrows and Resize's outline read apart, which their small icons
/// didn't), a solid accent tile while `lit`, and `hint` (name and key) on
/// hover.
fn tool_button(
    ui: &mut egui::Ui,
    tool: crate::gizmo::Tool,
    hint: &str,
    lit: bool,
) -> egui::Response {
    let size = egui::vec2(TOOL_SIZE, TOOL_SIZE);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, ui.is_enabled(), lit, tool.label())
    });
    if ui.is_rect_visible(rect) {
        let palette = theme::palette(ui.ctx());
        let painter = ui.painter();
        if lit {
            painter.rect_filled(
                rect,
                theme::radius::CONTROL,
                theme::mix(palette.accent_solid, palette.app_bg, 0.3),
            );
            painter.rect_stroke(
                rect,
                theme::radius::CONTROL,
                egui::Stroke::new(1.0_f32, palette.accent),
                egui::StrokeKind::Inside,
            );
        } else {
            crate::widgets::paint_hover(ui, rect, &response, false, theme::radius::CONTROL);
        }
        super::ribbon_pictures::draw_tool(painter, rect.shrink(2.0), tool);
    }
    response.on_hover_text(hint)
}

/// The side of a Scene tool's button on the bar: a little bigger than the
/// bar's icon buttons, as they're the buttons used most.
const TOOL_SIZE: f32 = HEIGHT - 6.0;

#[cfg(test)]
mod tests {
    use axcenity_render::RenderStats;

    use super::*;

    fn cost(cpu_ms: f32, gpu_ms: Option<f32>) -> RenderCost {
        RenderCost {
            cpu: Duration::from_secs_f32(cpu_ms / 1000.0),
            lights: 0,
            stats: RenderStats {
                gpu_time: gpu_ms.map(|ms| Duration::from_secs_f32(ms / 1000.0)),
                gpu_timing: gpu_ms.is_some(),
                ..RenderStats::default()
            },
        }
    }

    /// Records `count` frames `apart_ms` after one another, each with
    /// `cost`, and returns when the last one was.
    fn frames(
        bar: &mut ViewportBar,
        from: Instant,
        count: u32,
        apart_ms: u64,
        cost: RenderCost,
    ) -> Instant {
        let mut at = from;
        for _ in 0..count {
            at += Duration::from_millis(apart_ms);
            bar.record(Some(cost), Duration::ZERO, at);
        }
        at
    }

    #[test]
    fn the_frame_rate_is_the_rate_frames_are_shown_at() {
        let mut bar = ViewportBar::default();
        assert_eq!(bar.fps_text(), "– FPS");
        // 14 ms on the CPU and 24 ms on the GPU, one after the other and
        // then a wait for the display: 40 ms from frame to frame is 25
        // frames a second, whatever the larger of the two would allow.
        let start = Instant::now();
        frames(&mut bar, start, 60, 40, cost(14.0, Some(24.0)));
        assert_eq!(bar.fps_text(), "25 FPS");
        let tooltip = bar.fps_tooltip(0);
        assert!(tooltip.contains("40.0 ms between frames"), "{tooltip}");
        assert!(tooltip.contains("CPU 14.0 ms"), "{tooltip}");
        assert!(tooltip.contains("GPU 24.0 ms"), "{tooltip}");
    }

    #[test]
    fn one_frame_alone_has_no_rate_yet() {
        let mut bar = ViewportBar::default();
        bar.record(Some(cost(1.0, Some(5.0))), Duration::ZERO, Instant::now());
        assert_eq!(bar.fps_text(), "– FPS");
    }

    #[test]
    fn a_pause_between_frames_is_not_a_slow_frame() {
        // The editor draws when something happens: the gap before a frame
        // drawn after a rest says nothing about how fast frames come.
        let mut bar = ViewportBar::default();
        let at = frames(&mut bar, Instant::now(), 60, 10, cost(2.0, Some(3.0)));
        assert_eq!(bar.fps_text(), "100 FPS");
        let later = at + Duration::from_secs(3);
        bar.record(Some(cost(2.0, Some(3.0))), Duration::ZERO, later);
        assert_eq!(bar.fps_text(), "100 FPS");
        // Frames coming again at another pace are followed.
        frames(&mut bar, later, 80, 20, cost(2.0, Some(3.0)));
        assert_eq!(bar.fps_text(), "50 FPS");
    }

    #[test]
    fn the_tooltip_says_what_the_whole_editor_frame_costs() {
        let mut bar = ViewportBar::default();
        for _ in 0..60 {
            bar.note_editor_frame(Duration::from_millis(30));
        }
        frames(&mut bar, Instant::now(), 60, 50, cost(14.0, Some(24.0)));
        let tooltip = bar.fps_tooltip(60);
        assert!(
            tooltip.contains("the whole editor frame 30.0 ms"),
            "{tooltip}"
        );
        assert!(tooltip.contains("60 Hz"), "{tooltip}");
    }

    #[test]
    fn a_frame_rate_held_to_the_steady_grid_says_so() {
        // 9 ms of work a frame, shown every 16.7 ms because someone chose a
        // 60 Hz frame rate limit: the bar must not
        // read as if the scene could only reach 60.
        let mut bar = ViewportBar::default();
        let mut at = Instant::now();
        for _ in 0..90 {
            at += Duration::from_micros(16_667);
            bar.note_editor_frame(Duration::from_millis(10));
            bar.note_pace(Pace::Held(60));
            bar.record(Some(cost(9.0, Some(6.0))), Duration::ZERO, at);
        }
        assert_eq!(bar.fps_text(), "60 FPS (held)");
        let tooltip = bar.fps_tooltip(60);
        assert!(tooltip.contains("held to the 60 Hz limit"), "{tooltip}");
        assert!(!tooltip.contains("  "), "no runs of spaces: {tooltip}");
        assert!(tooltip.contains("Frame rate limit"), "{tooltip}");
        // The slower of the editor's CPU frame and the GPU's: 10 ms.
        assert!(tooltip.contains("about 100 a second without"), "{tooltip}");
        // Frames that stop being held stop saying so.
        for _ in 0..90 {
            at += Duration::from_millis(25);
            bar.note_pace(Pace::Free);
            bar.record(Some(cost(20.0, Some(6.0))), Duration::ZERO, at);
        }
        assert_eq!(bar.fps_text(), "40 FPS");
    }

    #[test]
    fn with_no_limit_the_bar_reads_the_real_rate_unmarked() {
        // Paul's report: "60 FPS (held)" with the editor focused, 120 with
        // it in the background. With no frame rate limit (the default)
        // frames are never held, so the bar reads what's shown, unmarked,
        // and the tooltip doesn't talk of a hold.
        let mut bar = ViewportBar::default();
        let mut at = Instant::now();
        for _ in 0..120 {
            at += Duration::from_micros(8_333);
            bar.note_editor_frame(Duration::from_millis(5));
            bar.note_pace(Pace::Free);
            bar.record(Some(cost(5.0, Some(4.0))), Duration::ZERO, at);
        }
        assert_eq!(bar.fps_text(), "120 FPS");
        let tooltip = bar.fps_tooltip(0);
        assert!(tooltip.contains("No frame rate limit is set"), "{tooltip}");
        assert!(!tooltip.contains("held"), "{tooltip}");
        assert!(!tooltip.contains("  "), "no runs of spaces: {tooltip}");
    }

    #[test]
    fn moving_scenery_in_an_untouched_editor_reads_its_own_rate() {
        // Nobody touches the editor; the wind moves the plants, drawn as
        // fast as they can be, so the rate shown is the scene's.
        let mut bar = ViewportBar::default();
        let mut at = Instant::now();
        for _ in 0..90 {
            at += Duration::from_micros(8_333);
            bar.note_pace(Pace::Free);
            bar.record(Some(cost(7.0, Some(6.0))), Duration::ZERO, at);
        }
        assert_eq!(bar.fps_text(), "120 FPS");
    }

    #[test]
    fn the_frame_log_reports_every_two_seconds() {
        let mut bar = ViewportBar::default();
        let start = Instant::now();
        let mut lines = Vec::new();
        let mut at = start;
        for _ in 0..120 {
            at += Duration::from_millis(40);
            bar.record(Some(cost(14.0, Some(24.0))), Duration::ZERO, at);
            lines.extend(bar.log_line(at));
        }
        // 4.8 seconds of frames: a line at two seconds and one at four.
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("frames: 25.0 a second"), "{lines:?}");
        assert!(lines[0].contains("viewport CPU 14.0 ms"), "{lines:?}");
        assert!(lines[0].contains("GPU 24.0 ms"), "{lines:?}");
        assert!(!lines[0].contains("drawing, ms"), "no sections were timed");
    }

    #[test]
    fn the_frame_log_says_where_the_viewports_drawing_went() {
        let mut bar = ViewportBar::default();
        let mut with_sections = cost(14.0, Some(24.0));
        with_sections.stats.cpu_times[CpuSection::Plan as usize] = Duration::from_millis(3);
        with_sections.stats.cpu_times[CpuSection::RayScene as usize] = Duration::from_micros(2500);
        // Too small to be worth a place in the line.
        with_sections.stats.cpu_times[CpuSection::Posing as usize] = Duration::from_micros(10);
        let mut at = Instant::now();
        let mut lines = Vec::new();
        for _ in 0..60 {
            at += Duration::from_millis(40);
            bar.record(Some(with_sections), Duration::ZERO, at);
            lines.extend(bar.log_line(at));
        }
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0].contains("\n  drawing, ms: Culling and batches 3.00, Ray traced scene 2.50\n"),
            "{lines:?}"
        );
    }

    #[test]
    fn the_bar_moves_the_legend_down_only_when_it_shows() {
        assert_eq!(top_inset(true, 800.0), HEIGHT + MARGIN);
        assert_eq!(top_inset(false, 800.0), 0.0);
        assert_eq!(top_inset(true, 200.0), 0.0);

        let viewport = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
        let bar_bottom = viewport.min.y + MARGIN + HEIGHT;
        let below = below_bar(viewport, true);
        assert!(below.min.y >= bar_bottom);
        assert_eq!(below_bar(viewport, false), viewport);
    }
}
