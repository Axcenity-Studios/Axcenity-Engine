//! The Profiler panel: what the game costs while it plays, from the
//! measurements Play's frame loop (`Session::frame`) and the viewport
//! already take. The panel only reads them, so closing it changes nothing
//! in the game.
//!
//! Four tabs: **Game** (frame rate, memory, physics, audio, scripts and
//! the network), **Scripts** (which handlers and functions cost the most,
//! while recording; `profiler/scripts.rs`), **Graphics** (frame and pass times, draws, culling,
//! levels of detail, GPU memory and shaders, all from [`RenderStats`]) and
//! **Memory** (roadmap G7: what the game holds by kind, from
//! `Session::memory`, the GPU's share, and the Instances by class; how the
//! total moved over the last minute or so, each kind's peak and change since
//! Play started, and the project's memory budget, with a warning in Output
//! the first time the game goes over one).
//!
//! A fifth tab, **Reports** (performance initiative PI-2;
//! `profiler/reports.rs`, `profiler/capture.rs`), records a stretch of Play
//! and saves its report in the project's `.axcenity/profiles/`, to read,
//! export and compare with later ones.
//!
//! A sixth, **Usage** (`profiler/usage.rs`), graphs what the editor and the
//! whole computer use (CPU, memory, GPU, video memory and disk), in or out
//! of Play, from the `usage` crate's monitor thread.
//!
//! Readings start fresh at each Play, update every frame, and freeze at
//! Stop (Usage's carry on). The player has no profiler.

use axcenity_locale::{tr, tr_args, tr_key};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

use axcenity_core::bench::{Bound, FramePacing};
use axcenity_core::memory::MemoryBreakdown;
use axcenity_project::memory_budget::MemoryBudget;
use axcenity_render::{FramePass, LOD_LEVELS, RenderStats, SHADOW_CASCADE_COUNT, ShaderError};
use eframe::egui::{self, RichText};

use crate::responsive;
use crate::theme::{self, type_scale};
use crate::widgets;

mod capture;
mod reports;
mod scripts;
mod usage;

/// How many frames the readings average over: about two seconds at 60 fps.
const WINDOW: usize = 120;
/// How many frames the frame-time graph keeps: ten seconds at 60 fps, so a
/// spike is still there to hover after Pause.
const GRAPH_FRAMES: usize = 600;
/// Asking the OS for the process's memory every frame would be wasted
/// work; every this many frames is plenty.
const MEMORY_EVERY: u64 = 15;
/// How many memory samples the Memory tab's chart keeps: at 60 fps and
/// one every [`MEMORY_EVERY`] frames, the last minute.
const MEMORY_HISTORY: usize = 240;
/// How many rows [`MemoryBreakdown::rows`] has.
const MEMORY_ROWS: usize = 7;
/// How many classes the Memory tab lists, the most bytes first.
const MEMORY_CLASSES: usize = 12;
/// The width the six tabs need side by side.
const TABS_WIDTH: f32 = 430.0;
/// The narrowest a column of sections is: wider panels lay their sections
/// side by side, up to [`MAX_COLUMNS`] of them. Wide enough for a name and
/// the longest reading beside it ("12.34 ms (peak 56.78 ms)").
const COLUMN_MIN: f32 = 300.0;
const MAX_COLUMNS: usize = 3;
/// The frame-time graph's height.
const GRAPH_HEIGHT: f32 = 72.0;
/// How far either side of the pointer the graph looks for the frame to
/// show, in points.
const HOVER_REACH: f32 = 3.0;
/// A frame at 60 fps, in milliseconds: the graph's reference line.
const FRAME_BUDGET_MS: f32 = 1000.0 / 60.0;
/// How many shader messages the Graphics tab keeps, newest last.
const SHADER_MESSAGES: usize = 20;

/// What one Play frame's steps took on the CPU.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameCost {
    /// Input, resuming tasks, and the frame's events (`Touched`, `Heartbeat`).
    pub scripts: Duration,
    pub physics: Duration,
    /// Fixed 60 Hz steps run this frame (0 to N).
    pub physics_steps: u32,
    /// Applying sound commands and syncing every Sound. Mixing runs on the
    /// audio thread and isn't counted.
    pub audio: Duration,
    /// Animators and property animations.
    pub animation: Duration,
    /// How long each thread spent posing skeletons, inside `animation`
    /// (unified Phase 93).
    pub posing: PosingThreads,
    /// Faces by LOD, and what they cost (facial animation F7).
    pub faces: axcenity_anim::FaceStats,
    /// The whole game frame, steps 1 to 4.
    pub total: Duration,
}

/// Posing time by thread: the calling (main) thread first, then the
/// animation pool's threads in order (`anim 0`, `anim 1`, …; more than
/// the slots share the last).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PosingThreads(pub [Duration; PosingThreads::SLOTS]);

impl PosingThreads {
    pub const SLOTS: usize = 1 + axcenity_anim::ANIM_MAX_THREADS;

    /// From the names `Animators::thread_times` gives.
    pub fn of(times: &axcenity_anim::ThreadTimes) -> Self {
        let mut slots = [Duration::ZERO; Self::SLOTS];
        for (name, time) in times {
            let slot = name
                .strip_prefix("anim ")
                .and_then(|index| index.parse::<usize>().ok())
                .map_or(0, |index| (index + 1).min(Self::SLOTS - 1));
            slots[slot] += *time;
        }
        Self(slots)
    }

    /// Each slot's name, as the panel shows it.
    fn name(slot: usize) -> String {
        match slot {
            0 => tr("Main thread").to_owned(),
            slot => tr_args("Thread {slot}", &[("slot", &slot)]),
        }
    }
}

impl FrameCost {
    /// A frame's cost from the benchmark steps it was timed in.
    pub fn from_laps(
        laps: &axcenity_core::bench::Laps,
        physics_steps: u32,
        total: Duration,
    ) -> Self {
        let mut cost = FrameCost {
            physics_steps,
            total,
            ..FrameCost::default()
        };
        for &(name, time) in laps.stages() {
            match name {
                "Input" | "Scripts" | "Heartbeat" | "RenderStep" => cost.scripts += time,
                "Physics" => cost.physics += time,
                "Audio" => cost.audio += time,
                "Animation" => cost.animation += time,
                _ => {}
            }
        }
        cost
    }
}

/// How much the game has to simulate.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GameLoad {
    /// Parts in the physics simulation, anchored ones included.
    pub bodies: usize,
    pub sounds_playing: usize,
    /// Both Lua heaps (server and client).
    pub lua_bytes: usize,
    /// Whether the game's loading screen covers the view: those frames
    /// draw the screen alone, so a recording leaves them out.
    pub loading: bool,
}

/// What drawing the game in the viewport took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderCost {
    /// Building the draw list and recording the GPU's work, on the CPU.
    pub cpu: Duration,
    pub lights: usize,
    pub stats: RenderStats,
}

#[derive(Clone, Copy, Debug, Default)]
struct Sample {
    game: FrameCost,
    load: GameLoad,
    render: RenderCost,
    /// Wall time since the frame before, for the frame rate.
    interval: Option<Duration>,
    /// Whether the viewport drew this frame. Until it does, `render` holds
    /// the last drawing's counts (with no CPU time), so the newest counts
    /// are always there to show.
    drawn: bool,
    /// Whether `render`'s GPU time is a new reading, not one an earlier
    /// frame already counted (the GPU's times come back a frame or two
    /// late, and the newest stands until the next).
    gpu_fresh: bool,
}

/// Whether `stats` brings a GPU reading that `last` (the readings counted
/// so far) doesn't include. A renderer that doesn't count its readings
/// (`gpu_readings` 0) gives a new one with each frame.
fn fresh_gpu(stats: &RenderStats, last: u64) -> bool {
    stats.gpu_time.is_some() && (stats.gpu_readings == 0 || stats.gpu_readings > last)
}

/// Whether the readings are of the game playing now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    /// Nothing has played yet.
    #[default]
    Empty,
    Live,
    /// Play stopped; the readings are its last ones.
    Frozen,
}

/// Which of the panel's tabs is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Game,
    Scripts,
    Graphics,
    Memory,
    Reports,
    Usage,
}

/// The profiler's numbers for the `fps` readout ([`Profiler::readout`]).
pub struct Readout {
    pub low_fps: f32,
    pub cpu_ms: f32,
    pub gpu_ms: Option<f32>,
    pub bound: &'static str,
    pub stats: RenderStats,
}

#[derive(Default)]
pub struct Profiler {
    pub tab: Tab,
    /// The Scripts tab: whether it's recording, and what it recorded.
    scripts: scripts::ScriptTab,
    samples: VecDeque<Sample>,
    /// The frame-time graph's frames, oldest first: the last
    /// [`GRAPH_FRAMES`].
    graph: VecDeque<FrameTimes>,
    /// The GPU readings counted so far ([`RenderStats::gpu_readings`]).
    gpu_readings: u64,
    state: State,
    last_frame: Option<Instant>,
    frames: u64,
    /// The process's resident memory, as last asked; `None` where the OS
    /// doesn't say.
    memory: Option<usize>,
    /// The game's memory by kind, as last asked ([`Profiler::memory_due`]).
    breakdown: Option<MemoryBreakdown>,
    /// The first breakdown of this Play, to show what changed since.
    first_breakdown: Option<MemoryBreakdown>,
    /// Each breakdown's counted total, oldest first.
    memory_history: VecDeque<usize>,
    /// The largest bytes of each [`MemoryBreakdown::rows`] row this Play.
    peak_rows: [usize; MEMORY_ROWS],
    /// The largest counted total this Play.
    peak_total: usize,
    /// The project's memory budget (Settings > This project), kept across
    /// Plays.
    budget: MemoryBudget,
    /// Which of [`budget_rows`]' limits this Play has gone over, so each
    /// warns once.
    warned: [bool; 3],
    /// Warnings not yet handed to Output ([`Profiler::take_warnings`]).
    warnings: Vec<String>,
    /// Each client's connection to the server, as last measured (Play with
    /// several clients, Phase 67).
    network: Vec<NetworkRow>,
    /// Materials' surface shaders that didn't compile, as reported (each
    /// once, in or out of Play), so they're kept across Plays.
    shader_messages: VecDeque<String>,
    /// What Record is keeping, while it's on (PI-2).
    capture: Option<capture::Capture>,
    /// The Reports tab, kept across Plays.
    reports: reports::ReportsTab,
    /// What the editor and the computer use, for the Usage tab: read on
    /// its own thread while the panel shows, kept across Plays.
    usage: axcenity_usage::Monitor,
}

/// One client's connection, from the server's end.
#[derive(Clone, Debug, PartialEq)]
pub struct NetworkRow {
    pub player: String,
    /// The round trip, in seconds.
    pub ping: f64,
    /// Bytes a second the server sends them, and gets from them.
    pub sent: f64,
    pub received: f64,
    /// The share of packets lost, 0 to 1.
    pub loss: f64,
    /// Instances in their world.
    pub instances: usize,
}

impl Profiler {
    /// Play started: the readings start again.
    pub fn start(&mut self) {
        *self = Profiler {
            state: State::Live,
            tab: self.tab,
            scripts: self.scripts.for_next_play(),
            shader_messages: std::mem::take(&mut self.shader_messages),
            budget: self.budget,
            reports: std::mem::take(&mut self.reports),
            usage: std::mem::take(&mut self.usage),
            ..Profiler::default()
        };
    }

    /// Play stopped: the readings stay as they were, marked as stopped.
    pub fn stop(&mut self) {
        if self.state == State::Live {
            // Stop ends a recording too, and saves its report.
            self.stop_recording();
            self.state = State::Frozen;
            self.last_frame = None;
        }
    }

    pub fn is_live(&self) -> bool {
        self.state == State::Live
    }

    /// One game frame ran (not while paused at a breakpoint).
    pub fn record_game(&mut self, game: FrameCost, load: GameLoad) {
        if !self.is_live() {
            return;
        }
        let now = Instant::now();
        let interval = self.last_frame.map(|last| now - last);
        self.last_frame = Some(now);
        if self.frames.is_multiple_of(MEMORY_EVERY) {
            self.memory = memory_stats::memory_stats().map(|stats| stats.physical_mem);
        }
        self.frames += 1;
        // The viewport draws after the game frame; until then, the last
        // frame's counts stand in (not its CPU time: that frame has it).
        let render = self.samples.back().map(|last| RenderCost {
            cpu: Duration::ZERO,
            ..last.render
        });
        if self.samples.len() == WINDOW {
            self.samples.pop_front();
        }
        let sample = Sample {
            game,
            load,
            render: render.unwrap_or_default(),
            interval,
            drawn: false,
            gpu_fresh: false,
        };
        if self.graph.len() == GRAPH_FRAMES {
            self.graph.pop_front();
        }
        self.graph.push_back(FrameTimes::of(&sample));
        self.samples.push_back(sample);
        if let Some(capture) = &mut self.capture {
            if load.loading {
                capture.skip_loading();
            } else {
                capture.record_game(game, interval);
                capture.record_memory(self.memory);
            }
        }
    }

    /// True on the frames the game's memory breakdown should be asked for
    /// and handed to [`record_memory`](Self::record_memory): it walks every
    /// Instance and asset, so every few frames while live.
    pub fn memory_due(&self) -> bool {
        self.is_live() && self.frames.is_multiple_of(MEMORY_EVERY)
    }

    /// The game's memory by kind, for the Memory tab: kept in the history
    /// and the peaks, and checked against the budget.
    pub fn record_memory(&mut self, breakdown: MemoryBreakdown) {
        if !self.is_live() {
            return;
        }
        let total = breakdown.total();
        if self.memory_history.len() == MEMORY_HISTORY {
            self.memory_history.pop_front();
        }
        self.memory_history.push_back(total);
        self.peak_total = self.peak_total.max(total);
        for (peak, (_, _, size)) in self.peak_rows.iter_mut().zip(breakdown.rows()) {
            *peak = (*peak).max(size);
        }
        for (index, (name, used, limit)) in budget_rows(&breakdown, &self.budget)
            .into_iter()
            .enumerate()
        {
            let Some(limit) = limit else { continue };
            if used > megabytes(limit) && !self.warned[index] {
                self.warned[index] = true;
                self.warnings.push(format!(
                    "Memory: {name} is {}, over its {limit} MB budget \
                     (Settings > This project > Memory budget).",
                    bytes(used)
                ));
            }
        }
        self.first_breakdown
            .get_or_insert_with(|| breakdown.clone());
        self.breakdown = Some(breakdown);
    }

    /// The project's memory budget, to compare the game with.
    pub fn set_budget(&mut self, budget: MemoryBudget) {
        self.budget = budget;
    }

    pub fn budget(&self) -> MemoryBudget {
        self.budget
    }

    /// The budget warnings since last asked, for Output.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// The memory breakdown last recorded, for the Game Console.
    pub fn breakdown(&self) -> Option<&MemoryBreakdown> {
        self.breakdown.as_ref()
    }

    /// Each client's connection this frame.
    pub fn record_network(&mut self, rows: Vec<NetworkRow>) {
        if self.is_live() {
            self.network = rows;
        }
    }

    /// Surface shaders the renderer just found don't compile.
    pub fn record_shader_errors(&mut self, errors: &[ShaderError]) {
        for error in errors {
            if self.shader_messages.len() == SHADER_MESSAGES {
                self.shader_messages.pop_front();
            }
            self.shader_messages.push_back(error.to_string());
        }
    }

    /// What the `fps` readout shows during Play: the 1% low, the CPU's
    /// and GPU's times, what limits the frame and the newest drawing
    /// numbers. `None` before the first frame.
    pub fn readout(&self) -> Option<Readout> {
        let summary = self.summary()?;
        Some(Readout {
            low_fps: summary.low_fps.unwrap_or(0.0) as f32,
            cpu_ms: summary.cpu.as_secs_f32() * 1000.0,
            gpu_ms: summary.gpu.map(|gpu| gpu.as_secs_f32() * 1000.0),
            bound: summary.bound.label(),
            stats: summary.stats,
        })
    }

    /// The viewport drew the game frame just recorded.
    pub fn record_render(&mut self, render: RenderCost) {
        if self.is_live()
            && let Some(last) = self.samples.back_mut()
        {
            last.render = render;
            last.drawn = true;
            last.gpu_fresh = fresh_gpu(&render.stats, self.gpu_readings);
            self.gpu_readings = self.gpu_readings.max(render.stats.gpu_readings);
            if let Some(times) = self.graph.back_mut() {
                *times = FrameTimes::of(last);
            }
            if let Some(capture) = &mut self.capture {
                capture.record_render(&render);
            }
        }
    }

    /// The readings: averages over the last frames, with the newest counts.
    fn summary(&self) -> Option<Summary> {
        let newest = self.samples.back()?;
        let count = self.samples.len() as u32;
        let average =
            |time: fn(&Sample) -> Duration| self.samples.iter().map(time).sum::<Duration>() / count;
        let intervals: Vec<Duration> = self.samples.iter().filter_map(|s| s.interval).collect();
        let fps = (!intervals.is_empty()).then(|| {
            let mean = intervals.iter().sum::<Duration>() / intervals.len() as u32;
            1.0 / mean.as_secs_f64().max(1e-6)
        });
        // Each GPU reading once, as a recording's report counts them.
        let fresh = || self.samples.iter().filter(|s| s.gpu_fresh);
        let gpu: Vec<Duration> = fresh().filter_map(|s| s.render.stats.gpu_time).collect();
        let low_fps = FramePacing::of(&intervals).map(|pacing| pacing.low_1pct_fps);
        let cpu = average(|s| s.game.total + s.render.cpu);
        let bound = match (intervals.is_empty(), mean(&gpu)) {
            (false, gpu) => Bound::of(
                (intervals.iter().sum::<Duration>() / intervals.len() as u32).as_secs_f64()
                    * 1000.0,
                cpu.as_secs_f64() * 1000.0,
                gpu.map(|gpu| gpu.as_secs_f64() * 1000.0),
            ),
            (true, _) => Bound::Unknown,
        };
        Some(Summary {
            fps,
            low_fps,
            bound,
            cpu: average(|s| s.game.total + s.render.cpu),
            cpu_peak: self
                .samples
                .iter()
                .map(|s| s.game.total + s.render.cpu)
                .max()
                .unwrap_or_default(),
            gpu: mean(&gpu),
            gpu_timing: newest.render.stats.gpu_timing,
            passes: FramePass::ALL.map(|pass| {
                let times: Vec<Duration> = fresh()
                    .filter_map(|s| s.render.stats.pass_time(pass))
                    .collect();
                mean(&times)
            }),
            cascades: std::array::from_fn(|cascade| {
                let times: Vec<Duration> = fresh()
                    .filter_map(|s| s.render.stats.cascade_times[cascade])
                    .collect();
                mean(&times)
            }),
            memory: self.memory,
            lua_bytes: newest.load.lua_bytes,
            faces: newest.game.faces,
            face_time: average(|s| s.game.faces.time),
            scripts: average(|s| s.game.scripts),
            animation: average(|s| s.game.animation),
            posing: PosingThreads(std::array::from_fn(|slot| {
                self.samples
                    .iter()
                    .map(|s| s.game.posing.0[slot])
                    .sum::<Duration>()
                    / count
            })),
            physics: average(|s| s.game.physics),
            physics_steps: self
                .samples
                .iter()
                .map(|s| f64::from(s.game.physics_steps))
                .sum::<f64>()
                / f64::from(count),
            bodies: newest.load.bodies,
            render_cpu: average(|s| s.render.cpu),
            stats: newest.render.stats,
            lights: newest.render.lights,
            audio: average(|s| s.game.audio),
            sounds_playing: newest.load.sounds_playing,
            history: self.graph.iter().copied().collect(),
        })
    }

    /// The panel.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        // Usage keeps reading while the panel shows, whichever tab, so its
        // graphs have the last minutes when opened.
        self.usage.watch();
        let palette = theme::palette(ui.ctx());
        let (status, color) = match self.state {
            State::Empty => (tr("Not playing"), palette.text_weak),
            State::Live if self.is_recording() => (tr("Live, recording"), palette.error),
            State::Live => (tr("Live"), palette.success),
            State::Frozen => (tr("Stopped: last Play's readings"), palette.text_weak),
        };
        let tabs = [
            (Tab::Game, None, tr("Game")),
            (Tab::Scripts, None, tr("Scripts")),
            (Tab::Graphics, None, tr("Graphics")),
            (Tab::Memory, None, tr("Memory")),
            (Tab::Reports, None, tr("Reports")),
            (Tab::Usage, None, tr("Usage")),
        ];
        ui.horizontal_wrapped(|ui| {
            // Six tabs don't fit a narrow column; a list does.
            if ui.available_width() >= TABS_WIDTH {
                widgets::segmented(ui, &mut self.tab, &tabs);
            } else {
                let shown = tabs
                    .iter()
                    .find(|tab| tab.0 == self.tab)
                    .map_or("", |tab| tab.2);
                egui::ComboBox::from_id_salt("profiler tab")
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (tab, _, label) in tabs {
                            ui.selectable_value(&mut self.tab, tab, label);
                        }
                    });
            }
            ui.label(RichText::new(theme::with_icon(theme::icons::CIRCLE, status)).color(color));
        });
        if self.tab == Tab::Scripts {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.scripts_tab(ui));
            return;
        }
        if self.tab == Tab::Usage {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.usage_tab(ui));
            return;
        }
        if self.tab == Tab::Reports {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| self.reports_tab(ui));
            return;
        }
        let summary = self.summary();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let Some(summary) = &summary else {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(
                            "Press Play to profile the game. Readings average the last two \
                             seconds.",
                        ))
                        .color(palette.text_secondary),
                    );
                    if self.tab == Tab::Graphics {
                        self.shaders(ui, None);
                    }
                    return;
                };
                ui.add_space(4.0);
                frame_graph(ui, &summary.history);
                ui.label(
                    RichText::new(tr(
                        "The graph keeps the last 10 seconds. Times below average the last 2 \
                         seconds and counts are the newest frame's; a recording's report \
                         covers all of it.",
                    ))
                    .size(type_scale::CAPTION)
                    .color(palette.text_weak),
                );
                match self.tab {
                    Tab::Game | Tab::Scripts | Tab::Reports | Tab::Usage => self.game(ui, summary),
                    Tab::Graphics => self.graphics(ui, summary),
                    Tab::Memory => self.memory(ui, summary),
                }
            });
    }

    /// The Game tab.
    fn game(&self, ui: &mut egui::Ui, summary: &Summary) {
        let mut grid = Grid::default();
        grid.section(tr("Frame"), |ui| {
            row(
                ui,
                tr("Frame rate"),
                summary
                    .fps
                    .map_or("-".into(), |fps| format!("{fps:.0} fps")),
            );
            row(
                ui,
                tr("1% low"),
                summary
                    .low_fps
                    .map_or("-".into(), |fps| format!("{fps:.0} fps")),
            );
            row(
                ui,
                tr("CPU time"),
                tr_args(
                    "{now} (peak {peak})",
                    &[
                        ("now", &millis(summary.cpu)),
                        ("peak", &millis(summary.cpu_peak)),
                    ],
                ),
            );
            // The CPU time is the game's steps below plus the viewport
            // drawing the frame, usually the larger part in a big scene
            // (its sections are in `AXCENITY_FRAME_LOG`'s lines).
            row(ui, tr("Rendering CPU"), millis(summary.render_cpu));
            row(
                ui,
                tr("GPU time"),
                gpu_text(summary.gpu, summary.gpu_timing),
            );
        });
        grid.section(tr("Memory"), |ui| {
            row(
                ui,
                tr("Editor process"),
                summary.memory.map_or("-".into(), bytes),
            );
            row(ui, tr("Lua"), bytes(summary.lua_bytes));
        });
        grid.section(tr("Physics"), |ui| {
            row(ui, "CPU", millis(summary.physics));
            row(
                ui,
                tr("Steps per frame"),
                format!("{:.1}", summary.physics_steps),
            );
            row(ui, tr("Bodies"), summary.bodies.to_string());
        });
        grid.section(tr("Audio"), |ui| {
            row(ui, "CPU", millis(summary.audio));
            row(ui, tr("Sounds playing"), summary.sounds_playing.to_string());
        });
        grid.section(tr("Scripts and animation"), |ui| {
            row(ui, tr("Scripts"), millis(summary.scripts));
            row(ui, tr("Animation"), millis(summary.animation));
        });
        // Where skeletons were posed: the main thread for a few, the
        // animation pool's threads for a crowd (unified Phase 93).
        let posing: Vec<(usize, Duration)> = summary
            .posing
            .0
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, time)| !time.is_zero())
            .collect();
        if !posing.is_empty() {
            grid.section(tr("Posing by thread"), move |ui| {
                for (slot, time) in posing {
                    row(ui, &PosingThreads::name(slot), millis(time));
                }
            });
        }
        // Faces by facial LOD (F7): how many at each level, how many were
        // worked out this frame, and the controls moving.
        let faces = summary.faces;
        if faces.faces.iter().sum::<usize>() > 0 {
            grid.section(tr("Faces"), move |ui| {
                for (lod, count) in axcenity_anim::FaceLod::ALL.iter().zip(faces.faces) {
                    if count > 0 {
                        row(ui, lod.label(), count.to_string());
                    }
                }
                row(ui, tr("Worked out"), faces.evaluated.to_string());
                row(ui, tr("Controls moving"), faces.controls.to_string());
                row(ui, tr("Time"), millis(summary.face_time));
            });
        }
        grid.section(tr("Network"), |ui| {
            if self.network.is_empty() {
                row(ui, tr("Clients"), tr("1 (no connections)").into());
            }
            for client in &self.network {
                row(
                    ui,
                    &client.player,
                    format!("{:.0} ms ping", client.ping * 1000.0),
                );
                row(
                    ui,
                    tr("  Sent"),
                    format!("{}/s", bytes(client.sent as usize)),
                );
                row(
                    ui,
                    tr("  Received"),
                    format!("{}/s", bytes(client.received as usize)),
                );
                row(
                    ui,
                    tr("  Packet loss"),
                    format!("{:.1}%", client.loss * 100.0),
                );
                row(ui, tr("  Instances"), client.instances.to_string());
            }
        });
        grid.show(ui);
    }

    /// The Graphics tab: the viewport's newest [`RenderStats`], with times
    /// averaged like the Game tab's.
    fn graphics(&self, ui: &mut egui::Ui, summary: &Summary) {
        let stats = &summary.stats;
        let mut grid = Grid::default();
        grid.section(tr("Frame"), |ui| {
            row(
                ui,
                tr("CPU frame"),
                tr_args(
                    "{now} (peak {peak})",
                    &[
                        ("now", &millis(summary.cpu)),
                        ("peak", &millis(summary.cpu_peak)),
                    ],
                ),
            );
            row(ui, tr("Rendering CPU"), millis(summary.render_cpu));
            row(
                ui,
                tr("GPU frame"),
                gpu_text(summary.gpu, summary.gpu_timing),
            );
            row(ui, tr("Limited by"), summary.bound.label().to_owned());
        });
        grid.section(tr("GPU passes"), |ui| {
            if summary.gpu_timing {
                for (pass, time) in FramePass::ALL.iter().zip(summary.passes) {
                    row(ui, pass.label(), time.map_or("off".into(), millis));
                    if *pass == FramePass::Shadows {
                        // Within Shadows, each of the sun's cascades it drew.
                        for (cascade, time) in summary.cascades.iter().enumerate() {
                            if let Some(time) = time {
                                row(
                                    ui,
                                    &tr_args(
                                        "  Sun cascade {cascade}",
                                        &[("cascade", &(cascade + 1))],
                                    ),
                                    millis(*time),
                                );
                            }
                        }
                    }
                }
            } else {
                row(ui, tr("Per pass"), tr("not available on this GPU").into());
            }
        });
        grid.section(tr("Draws"), |ui| {
            row(ui, tr("Draw calls"), stats.draw_calls.to_string());
            row(ui, tr("Batches"), stats.batches.to_string());
            row(ui, tr("Triangles"), thousands(stats.triangles));
            row(ui, tr("Vertices"), thousands(stats.vertices));
        });
        grid.section(tr("Culling"), |ui| {
            row(
                ui,
                tr("Items drawn"),
                tr_args(
                    "{drawn} of {submitted}",
                    &[
                        ("drawn", &stats.items_drawn),
                        ("submitted", &stats.items_submitted),
                    ],
                ),
            );
            row(ui, tr("Items culled"), stats.items_culled.to_string());
            row(
                ui,
                tr("Shadow casters"),
                tr_args(
                    "{drawn} drawn, {culled} culled",
                    &[
                        ("drawn", &stats.shadow_casters_drawn),
                        ("culled", &stats.shadow_casters_culled),
                    ],
                ),
            );
            row(ui, tr("Sprites culled"), stats.sprites_culled.to_string());
            row(
                ui,
                tr("GPU particles"),
                thousands(stats.gpu_particles.into()),
            );
            row(ui, tr("Lights"), summary.lights.to_string());
        });
        grid.section(tr("Levels of detail"), |ui| {
            for (name, count) in LOD_NAMES.iter().map(|name| tr(name)).zip(stats.lod_items) {
                row(ui, name, count.to_string());
            }
        });
        grid.section(tr("GPU memory"), |ui| {
            let kinds = [
                (tr("Textures"), stats.texture_bytes),
                (tr("Meshes"), stats.mesh_bytes),
                (tr("Render targets"), stats.target_bytes),
                (tr("Buffers"), stats.buffer_bytes),
            ];
            for (kind, count) in kinds {
                row(ui, kind, bytes(count as usize));
            }
            let total = kinds.iter().map(|(_, count)| count).sum::<u64>();
            row(ui, tr("Total"), bytes(total as usize));
        });
        // Where the render targets' bytes go (RP11), only kinds with any.
        grid.section(tr("Render targets"), |ui| {
            for (kind, count) in stats.targets.kinds() {
                if count > 0 {
                    row(ui, &capitalized(kind), bytes(count as usize));
                }
            }
        });
        grid.show(ui);
        self.shaders(ui, Some(stats));
    }

    /// The Memory tab: the process, what the game holds by kind (CPU),
    /// the GPU's share, and the classes with the most bytes.
    fn memory(&self, ui: &mut egui::Ui, summary: &Summary) {
        let stats = &summary.stats;
        let gpu = stats.texture_bytes + stats.mesh_bytes + stats.target_bytes + stats.buffer_bytes;
        section(ui, tr("Process"), |ui| {
            row(
                ui,
                tr("Editor process"),
                summary.memory.map_or("-".into(), bytes),
            );
            if let Some(breakdown) = &self.breakdown {
                row(ui, tr("Game (counted)"), bytes(breakdown.total()));
                row(ui, tr("Peak this Play"), bytes(self.peak_total));
            }
            row(ui, "GPU", bytes(gpu as usize));
        });
        let Some(breakdown) = &self.breakdown else {
            return;
        };
        let palette = theme::palette(ui.ctx());
        ui.add_space(6.0);
        let totals: Vec<f32> = self
            .memory_history
            .iter()
            .map(|&total| total as f32)
            .collect();
        let game_limit = self.budget.game_mb.map(|mb| megabytes(mb) as f32);
        bars(ui, &totals, MEMORY_HISTORY, game_limit);
        let mut grid = Grid::default();
        if !self.budget.is_empty() {
            grid.section(tr("Budget"), |ui| {
                for (name, used, limit) in budget_rows(breakdown, &self.budget) {
                    let Some(limit) = limit else { continue };
                    let over = used > megabytes(limit);
                    let color = if over { palette.warning } else { palette.text };
                    let value = format!("{} of {limit} MB", bytes(used));
                    row_colored(ui, name, value, color);
                }
            });
        }
        grid.section(tr("Game, by kind"), |ui| {
            for (name, count, size) in breakdown.rows() {
                let value = match count {
                    Some(count) => format!("{} ({})", bytes(size), thousands(count as u64)),
                    None => bytes(size),
                };
                row(ui, name, value);
            }
        });
        if let Some(first) = &self.first_breakdown {
            grid.section(tr("Since Play started"), |ui| {
                for (((name, _, now), (_, _, then)), peak) in breakdown
                    .rows()
                    .into_iter()
                    .zip(first.rows())
                    .zip(self.peak_rows)
                {
                    row(
                        ui,
                        name,
                        format!("{}, peak {}", change(now, then), bytes(peak)),
                    );
                }
            });
        }
        grid.section(tr("Instances by class"), |ui| {
            for (class, used) in breakdown.instances.classes.iter().take(MEMORY_CLASSES) {
                row(
                    ui,
                    class.as_str(),
                    format!("{} ({})", bytes(used.bytes), thousands(used.count as u64)),
                );
            }
            let more = breakdown
                .instances
                .classes
                .len()
                .saturating_sub(MEMORY_CLASSES);
            if more > 0 {
                row(ui, tr("Other classes"), more.to_string());
            }
        });
        grid.show(ui);
        ui.add_space(6.0);
        let budget_note = if self.budget.is_empty() {
            tr(" Set a budget in Settings > This project.")
        } else {
            ""
        };
        ui.label(
            RichText::new(tr_args(
                "Estimates of what each part holds; the process also has the editor, \
                 fonts and the allocator's spare room.{budget_note}",
                &[("budget_note", &budget_note)],
            ))
            .color(palette.text_weak)
            .size(type_scale::CAPTION),
        );
    }

    /// The surface shaders compiled, once a frame was drawn, and the
    /// messages of those that didn't compile.
    fn shaders(&self, ui: &mut egui::Ui, stats: Option<&RenderStats>) {
        section(ui, tr("Shaders"), |ui| {
            if let Some(stats) = stats {
                row(ui, tr("Surface shaders"), stats.surface_shaders.to_string());
                row(ui, tr("Not compiling"), stats.broken_shaders.to_string());
            }
            if self.shader_messages.is_empty() {
                row(ui, tr("Messages"), "none".into());
            }
        });
        let palette = theme::palette(ui.ctx());
        for message in &self.shader_messages {
            ui.label(RichText::new(message).color(palette.error));
        }
    }
}

/// The Graphics tab's names for [`RenderStats::lod_items`]' levels.
const LOD_NAMES: [&str; LOD_LEVELS] = [
    tr_key("Full detail"),
    tr_key("Level 1"),
    tr_key("Level 2"),
    tr_key("Level 3"),
];

/// The readings the panel shows.
struct Summary {
    fps: Option<f64>,
    /// The average frame rate of the slowest 1% of the kept frames.
    low_fps: Option<f64>,
    /// What limits the frame: the GPU, the CPU (game and drawing), or
    /// neither (the editor's own UI, or the display).
    bound: Bound,
    cpu: Duration,
    cpu_peak: Duration,
    gpu: Option<Duration>,
    gpu_timing: bool,
    /// Each pass's average GPU time, in [`FramePass::ALL`]'s order: `None`
    /// for one no recent frame drew.
    passes: [Option<Duration>; FramePass::COUNT],
    /// Each sun cascade's average GPU time, nearest first: `None` for one
    /// no recent frame drew.
    cascades: [Option<Duration>; SHADOW_CASCADE_COUNT],
    memory: Option<usize>,
    lua_bytes: usize,
    scripts: Duration,
    animation: Duration,
    /// Average posing time per thread.
    posing: PosingThreads,
    /// The newest frame's faces, and their average time.
    faces: axcenity_anim::FaceStats,
    face_time: Duration,
    physics: Duration,
    physics_steps: f64,
    bodies: usize,
    render_cpu: Duration,
    /// The newest frame's counts.
    stats: RenderStats,
    lights: usize,
    audio: Duration,
    sounds_playing: usize,
    /// Each frame's CPU times, oldest first, for the graph.
    history: Vec<FrameTimes>,
}

/// One frame's times in milliseconds, for the frame-time graph: the CPU's
/// steps, stacked, and the GPU's, drawn as a line over them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct FrameTimes {
    scripts: f32,
    physics: f32,
    animation: f32,
    /// The rest of the game's step: audio, faces and the engine's own.
    other: f32,
    /// Building and recording the frame's drawing.
    rendering: f32,
    gpu: Option<f32>,
}

impl FrameTimes {
    fn of(sample: &Sample) -> Self {
        let ms = |time: Duration| time.as_secs_f32() * 1000.0;
        let game = &sample.game;
        let parts = game.scripts + game.physics + game.animation;
        Self {
            scripts: ms(game.scripts),
            physics: ms(game.physics),
            animation: ms(game.animation),
            other: ms(game.total.saturating_sub(parts)),
            rendering: ms(sample.render.cpu),
            gpu: sample
                .drawn
                .then_some(sample.render.stats.gpu_time)
                .flatten()
                .map(ms),
        }
    }

    /// The CPU's whole frame.
    fn cpu(&self) -> f32 {
        self.scripts + self.physics + self.animation + self.other + self.rendering
    }

    /// The stacked parts, bottom first, with their names and colours
    /// (from [`series_colors`]).
    fn parts(&self, colors: [egui::Color32; 5]) -> [(&'static str, f32, egui::Color32); 5] {
        let [scripts, physics, animation, other, rendering] = colors;
        [
            (tr("Scripts"), self.scripts, scripts),
            (tr("Physics"), self.physics, physics),
            (tr("Animation"), self.animation, animation),
            (tr("Other game"), self.other, other),
            (tr("Rendering (CPU)"), self.rendering, rendering),
        ]
    }
}

/// The graph's colours: Scripts, Physics, Animation, Other game and
/// Rendering, then the GPU line's ([`gpu_color`]). The kinds' own colours
/// from the Explorer, so Scripts reads as scripts everywhere.
fn series_colors(ui: &egui::Ui) -> [egui::Color32; 5] {
    use axcenity_core::ClassName;
    let visuals = ui.visuals();
    let palette = theme::palette(ui.ctx());
    [
        theme::class_color(ClassName::Script, visuals),
        theme::class_color(ClassName::Part, visuals),
        theme::AnimKind::Clip.color(visuals),
        palette.text_muted,
        palette.accent,
    ]
}

fn gpu_color(ui: &egui::Ui) -> egui::Color32 {
    theme::class_color(axcenity_core::ClassName::PointLight, ui.visuals())
}

/// Sections side by side in as many columns as fit ([`COLUMN_MIN`]),
/// filled across then down so the first ones are read together; one under
/// another in a narrow column.
#[derive(Default)]
struct Grid<'a> {
    /// Each section's title, what draws it, and whether that is only
    /// rows (laid out as a form) or anything (a graph and its own form).
    sections: Vec<(&'static str, SectionRows<'a>, bool)>,
}

/// What draws a section's rows, once.
type SectionRows<'a> = Box<dyn FnOnce(&mut egui::Ui) + 'a>;

impl<'a> Grid<'a> {
    fn section(&mut self, title: &'static str, rows: impl FnOnce(&mut egui::Ui) + 'a) {
        self.sections.push((title, Box::new(rows), true));
    }

    /// A section that draws what it likes under its title.
    fn block(&mut self, title: &'static str, draw: impl FnOnce(&mut egui::Ui) + 'a) {
        self.sections.push((title, Box::new(draw), false));
    }

    fn show(self, ui: &mut egui::Ui) {
        let gap = ui.spacing().item_spacing.x;
        let fit = ((ui.available_width() + gap) / (COLUMN_MIN + gap)).floor() as usize;
        let columns = fit.clamp(1, MAX_COLUMNS).min(self.sections.len().max(1));
        let draw = |ui: &mut egui::Ui, title: &str, rows: SectionRows<'a>, form: bool| {
            if form {
                section(ui, title, rows);
            } else {
                ui.add_space(8.0);
                widgets::section_label(ui, title);
                ui.add_space(2.0);
                rows(ui);
            }
        };
        if columns == 1 {
            for (title, rows, form) in self.sections {
                draw(ui, title, rows, form);
            }
            return;
        }
        ui.columns(columns, |uis| {
            for (index, (title, rows, form)) in self.sections.into_iter().enumerate() {
                draw(&mut uis[index % columns], title, rows, form);
            }
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str, rows: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(8.0);
    widgets::section_label(ui, title);
    ui.add_space(2.0);
    responsive::form(ui, ("profiler", title), rows);
}

fn row(ui: &mut egui::Ui, name: &str, value: String) {
    let color = theme::palette(ui.ctx()).text;
    row_colored(ui, name, value, color);
}

fn row_colored(ui: &mut egui::Ui, name: &str, value: String, color: egui::Color32) {
    let palette = theme::palette(ui.ctx());
    ui.label(RichText::new(name).color(palette.text_secondary));
    ui.label(
        RichText::new(value)
            .family(egui::FontFamily::Monospace)
            .size(type_scale::BODY - 1.0)
            .color(color),
    );
    ui.end_row();
}

/// The rolling frame-time graph: each recent frame's CPU time as a bar
/// stacked by step (Scripts, Physics, Animation, the rest of the game, and
/// Rendering), the GPU's time as a line over them, and a line at 16.7 ms
/// (60 fps). A frame over it is a spike: its column is tinted and marked
/// at the top. Hovering a frame lists its times; a legend follows.
fn frame_graph(ui: &mut egui::Ui, frames: &[FrameTimes]) {
    let palette = theme::palette(ui.ctx());
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, GRAPH_HEIGHT), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, palette.inset);
    // Room over the 60 fps line, so it's never the top edge.
    let top = frames
        .iter()
        .map(|frame| frame.cpu().max(frame.gpu.unwrap_or(0.0)))
        .fold(FRAME_BUDGET_MS * 1.25, f32::max);
    let y_of = |ms: f32| rect.bottom() - rect.height() * (ms / top).clamp(0.0, 1.0);
    let bar = rect.width() / GRAPH_FRAMES as f32;
    let start = rect.right() - bar * frames.len() as f32;
    // Ten seconds of frames make bars under a pixel wide, so the pointer
    // picks the slowest frame within a few pixels: the spike being aimed at.
    let hovered = response.hover_pos().and_then(|pointer| {
        if pointer.x + HOVER_REACH < start {
            return None;
        }
        let index_at = |x: f32| ((x - start) / bar).floor().max(0.0) as usize;
        let first = index_at(pointer.x - HOVER_REACH);
        let last = index_at(pointer.x + HOVER_REACH).min(frames.len().checked_sub(1)?);
        (first..=last).max_by(|&a, &b| frames[a].cpu().total_cmp(&frames[b].cpu()))
    });
    let colors = series_colors(ui);
    let mut gpu_line = Vec::with_capacity(frames.len());
    for (index, frame) in frames.iter().enumerate() {
        let left = start + bar * index as f32;
        let right = left + (bar - 1.0).max(1.0);
        let spike = frame.cpu().max(frame.gpu.unwrap_or(0.0)) > FRAME_BUDGET_MS;
        if spike || hovered == Some(index) {
            let tint = if spike {
                palette.warning.gamma_multiply(0.16)
            } else {
                palette.control_hover
            };
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(left..=right, rect.y_range()),
                0.0,
                tint,
            );
        }
        let mut base = 0.0;
        for (_, ms, color) in frame.parts(colors) {
            if ms <= 0.0 {
                continue;
            }
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(left..=right, y_of(base + ms)..=y_of(base)),
                0.0,
                color,
            );
            base += ms;
        }
        if spike {
            painter.rect_filled(
                egui::Rect::from_x_y_ranges(left..=right, rect.top()..=rect.top() + 3.0),
                0.0,
                palette.warning,
            );
        }
        if let Some(gpu) = frame.gpu {
            gpu_line.push(egui::pos2((left + right) / 2.0, y_of(gpu)));
        }
    }
    if gpu_line.len() > 1 {
        painter.add(egui::Shape::line(
            gpu_line,
            egui::Stroke::new(1.5_f32, gpu_color(ui)),
        ));
    }
    // The 60 fps line, dashed, with its label at the left.
    let y = y_of(FRAME_BUDGET_MS);
    painter.extend(egui::Shape::dashed_line(
        &[egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        egui::Stroke::new(1.0_f32, palette.border_strong),
        4.0,
        3.0,
    ));
    painter.text(
        egui::pos2(rect.left() + 4.0, y - 2.0),
        egui::Align2::LEFT_BOTTOM,
        tr("16.7 ms · 60 fps"),
        egui::FontId::proportional(type_scale::CAPTION),
        palette.text_weak,
    );
    if let Some(frame) = hovered.map(|index| frames[index]) {
        response.on_hover_ui_at_pointer(|ui| {
            let total = frame.cpu();
            ui.label(RichText::new(format!("CPU {total:.2} ms")).strong());
            for (name, ms, color) in frame.parts(colors).into_iter().rev() {
                ui.label(RichText::new(format!("{name}: {ms:.2} ms")).color(color));
            }
            let gpu = frame
                .gpu
                .map_or(tr("not measured").to_owned(), |ms| format!("{ms:.2} ms"));
            ui.label(RichText::new(format!("GPU: {gpu}")).color(gpu_color(ui)));
        });
    }
    // The legend.
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let names = [
            tr("Scripts"),
            tr("Physics"),
            tr("Animation"),
            tr("Other game"),
            tr("Rendering"),
        ];
        let gpu = gpu_color(ui);
        for (name, color) in names.into_iter().zip(colors).chain([("GPU", gpu)]) {
            legend_key(ui, name, color);
        }
    });
}

/// A dot of `color` and its name, in the frame-time graph's legend: one
/// widget, so a wrapping row moves the whole key to the next line (a
/// nested row would run past a narrow panel's edge).
fn legend_key(ui: &mut egui::Ui, name: &str, color: egui::Color32) {
    const DOT: f32 = 8.0;
    const GAP: f32 = 4.0;
    let palette = theme::palette(ui.ctx());
    let text = ui.painter().layout_no_wrap(
        name.to_owned(),
        egui::FontId::proportional(type_scale::CAPTION),
        palette.text_secondary,
    );
    let size = egui::vec2(DOT + GAP + text.size().x, text.size().y.max(DOT));
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let dot = egui::Rect::from_center_size(
        egui::pos2(rect.left() + DOT / 2.0, rect.center().y),
        egui::Vec2::splat(DOT),
    );
    ui.painter().rect_filled(dot, 2.0, color);
    ui.painter().galley(
        egui::pos2(
            rect.left() + DOT + GAP,
            rect.center().y - text.size().y / 2.0,
        ),
        text,
        palette.text_secondary,
    );
}

/// `values` as bars, the newest at the right, room for `slots` of them,
/// scaled to the largest (or `limit`, if larger). Bars over `limit` are in
/// the warning color, and a line marks it.
fn bars(ui: &mut egui::Ui, values: &[f32], slots: usize, limit: Option<f32>) {
    let palette = theme::palette(ui.ctx());
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 40.0), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, palette.inset);
    let top = values
        .iter()
        .copied()
        .fold(limit.unwrap_or(0.0), f32::max)
        .max(f32::MIN_POSITIVE);
    let bar = rect.width() / slots as f32;
    let start = rect.right() - bar * values.len() as f32;
    for (index, &value) in values.iter().enumerate() {
        let height = rect.height() * (value / top).clamp(0.0, 1.0);
        let left = start + bar * index as f32;
        let color = if limit.is_some_and(|limit| value > limit) {
            palette.warning
        } else {
            palette.accent
        };
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(left, rect.bottom() - height),
                egui::pos2(left + bar.max(1.0), rect.bottom()),
            ),
            0.0,
            color,
        );
    }
    if let Some(limit) = limit {
        let y = rect.bottom() - rect.height() * limit / top;
        painter.hline(
            rect.x_range(),
            y,
            egui::Stroke::new(1.0_f32, palette.border_strong),
        );
    }
}

/// The budgeted figures: a name, the bytes used and the limit in MB.
fn budget_rows(
    breakdown: &MemoryBreakdown,
    budget: &MemoryBudget,
) -> [(&'static str, usize, Option<u32>); 3] {
    [
        (tr("Game"), breakdown.total(), budget.game_mb),
        (tr("Lua"), breakdown.lua, budget.lua_mb),
        (tr("Textures"), breakdown.textures.bytes, budget.textures_mb),
    ]
}

fn megabytes(mb: u32) -> usize {
    (mb as usize) << 20
}

/// How `now` differs from `then`: "+1.5 MB", "-512 KB" or "no change".
fn change(now: usize, then: usize) -> String {
    match now.cmp(&then) {
        std::cmp::Ordering::Equal => tr("no change").to_owned(),
        std::cmp::Ordering::Greater => format!("+{}", bytes(now - then)),
        std::cmp::Ordering::Less => format!("-{}", bytes(then - now)),
    }
}

/// The average of `times`, or `None` if there are none.
fn mean(times: &[Duration]) -> Option<Duration> {
    (!times.is_empty()).then(|| times.iter().sum::<Duration>() / times.len() as u32)
}

fn gpu_text(gpu: Option<Duration>, timing: bool) -> String {
    match gpu {
        Some(gpu) => millis(gpu),
        None if timing => "measuring...".into(),
        None => tr("not available on this GPU").into(),
    }
}

fn millis(time: Duration) -> String {
    format!("{:.2} ms", time.as_secs_f64() * 1000.0)
}

fn bytes(count: usize) -> String {
    let mb = count as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.2} GB", mb / 1024.0)
    } else if mb >= 1.0 {
        format!("{mb:.1} MB")
    } else {
        format!("{:.0} KB", count as f64 / 1024.0)
    }
}

/// `1234567` as `1,234,567`.
fn thousands(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// `text` with its first letter a capital, for a row's name.
fn capitalized(text: &str) -> String {
    let mut letters = text.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(ms: u64) -> FrameCost {
        FrameCost {
            physics: Duration::from_millis(ms),
            total: Duration::from_millis(ms),
            ..FrameCost::default()
        }
    }

    #[test]
    fn readings_start_at_play_follow_the_load_and_freeze_at_stop() {
        let mut profiler = Profiler::default();
        // Nothing is recorded outside Play.
        profiler.record_game(frame(1), GameLoad::default());
        assert!(profiler.summary().is_none());

        profiler.start();
        let light = GameLoad {
            bodies: 2,
            ..GameLoad::default()
        };
        for _ in 0..WINDOW {
            profiler.record_game(frame(1), light);
            profiler.record_render(RenderCost {
                lights: 2,
                ..RenderCost::default()
            });
        }
        let summary = profiler.summary().unwrap();
        assert_eq!(summary.physics, Duration::from_millis(1));
        assert_eq!((summary.bodies, summary.lights), (2, 2));

        // A heavier scene raises the numbers, and they drop back after.
        let heavy = GameLoad {
            bodies: 500,
            ..GameLoad::default()
        };
        for _ in 0..WINDOW {
            profiler.record_game(frame(9), heavy);
        }
        let summary = profiler.summary().unwrap();
        assert_eq!(summary.physics, Duration::from_millis(9));
        assert_eq!(summary.bodies, 500);
        for _ in 0..WINDOW {
            profiler.record_game(frame(1), light);
        }
        assert_eq!(
            profiler.summary().unwrap().physics,
            Duration::from_millis(1)
        );

        // Stop freezes the readings; frames after it don't change them.
        profiler.stop();
        assert!(!profiler.is_live());
        profiler.record_game(frame(50), heavy);
        assert_eq!(profiler.summary().unwrap().bodies, 2);
        // The next Play starts again from nothing.
        profiler.start();
        assert!(profiler.summary().is_none());
    }

    /// Each piece of text the panel shows, in the order it's drawn: a
    /// row's name is just before its value.
    fn shown_texts(profiler: &mut Profiler) -> Vec<String> {
        let ctx = theme::test_context();
        // Tall enough that nothing is scrolled out of view.
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(400.0, 2000.0),
            )),
            ..egui::RawInput::default()
        };
        let output = crate::theme::run(&ctx, input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| profiler.show(ui));
        });
        output
            .shapes
            .into_iter()
            .filter_map(|clipped| match clipped.shape {
                egui::Shape::Text(shape) => Some(shape.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    /// Every piece of text the panel shows.
    fn shown_text(profiler: &mut Profiler) -> String {
        shown_texts(profiler).join("\n")
    }

    fn timed_render(scene_ms: u64) -> RenderCost {
        let mut stats = RenderStats {
            gpu_timing: true,
            gpu_time: Some(Duration::from_millis(scene_ms + 1)),
            ..RenderStats::default()
        };
        stats.pass_times[FramePass::Scene as usize] = Some(Duration::from_millis(scene_ms));
        stats.pass_times[FramePass::PostProcessing as usize] = Some(Duration::from_millis(1));
        RenderCost {
            stats,
            ..RenderCost::default()
        }
    }

    #[test]
    fn the_panel_lists_each_passs_gpu_time_or_says_it_cant() {
        let mut profiler = Profiler::default();
        profiler.start();
        for scene_ms in [2, 4] {
            profiler.record_game(frame(1), GameLoad::default());
            profiler.record_render(timed_render(scene_ms));
        }
        // Averaged over the frames that drew each pass.
        let summary = profiler.summary().unwrap();
        assert_eq!(
            summary.passes[FramePass::Scene as usize],
            Some(Duration::from_millis(3))
        );
        assert_eq!(summary.passes[FramePass::Shadows as usize], None);
        profiler.tab = Tab::Graphics;
        let text = shown_text(&mut profiler);
        for pass in FramePass::ALL {
            assert!(text.contains(pass.label()), "{pass:?} in {text}");
        }
        assert!(text.contains("3.00 ms"), "{text}");
        assert!(!text.contains("not available"), "{text}");

        // A GPU without timestamps: the panel says so, once, for every pass.
        profiler.start();
        profiler.record_game(frame(1), GameLoad::default());
        profiler.record_render(RenderCost::default());
        let text = shown_text(&mut profiler);
        assert!(text.contains("Per pass"), "{text}");
        assert!(!text.contains(FramePass::Scene.label()), "{text}");
    }

    /// The Graphics tab's rows for `stats`, as they should read.
    fn graphics_rows(stats: &RenderStats) -> Vec<(&'static str, String)> {
        let total =
            stats.texture_bytes + stats.mesh_bytes + stats.target_bytes + stats.buffer_bytes;
        vec![
            ("Draw calls", stats.draw_calls.to_string()),
            ("Batches", stats.batches.to_string()),
            ("Triangles", thousands(stats.triangles)),
            ("Vertices", thousands(stats.vertices)),
            (
                "Items drawn",
                format!("{} of {}", stats.items_drawn, stats.items_submitted),
            ),
            ("Items culled", stats.items_culled.to_string()),
            (
                "Shadow casters",
                format!(
                    "{} drawn, {} culled",
                    stats.shadow_casters_drawn, stats.shadow_casters_culled
                ),
            ),
            ("Sprites culled", stats.sprites_culled.to_string()),
            ("GPU particles", thousands(stats.gpu_particles.into())),
            ("Full detail", stats.lod_items[0].to_string()),
            ("Level 1", stats.lod_items[1].to_string()),
            ("Level 2", stats.lod_items[2].to_string()),
            ("Textures", bytes(stats.texture_bytes as usize)),
            ("Meshes", bytes(stats.mesh_bytes as usize)),
            ("Render targets", bytes(stats.target_bytes as usize)),
            ("Buffers", bytes(stats.buffer_bytes as usize)),
            ("Total", bytes(total as usize)),
            ("Surface shaders", stats.surface_shaders.to_string()),
            ("Not compiling", stats.broken_shaders.to_string()),
        ]
    }

    /// Asserts the Graphics tab shows each of `stats`' numbers on its row.
    fn assert_graphics_tab_shows(profiler: &mut Profiler, stats: &RenderStats) {
        profiler.tab = Tab::Graphics;
        let texts = shown_texts(profiler);
        for (name, value) in graphics_rows(stats) {
            let at = texts.iter().position(|text| text == name);
            let shown = at.and_then(|at| texts.get(at + 1));
            assert_eq!(shown, Some(&value), "{name} in {texts:?}");
        }
    }

    #[test]
    fn the_graphics_tab_shows_every_render_stat_on_its_own_row() {
        // Every number different, so a row showing the wrong one fails.
        let stats = RenderStats {
            draw_calls: 11,
            triangles: 1_234_567,
            vertices: 2_345_678,
            items_submitted: 40,
            items_drawn: 31,
            batches: 7,
            items_culled: 9,
            shadow_casters_drawn: 21,
            shadow_casters_culled: 13,
            sprites_culled: 5,
            gpu_particles: 100_000,
            lod_items: [3, 4, 6, 0],
            surface_shaders: 2,
            broken_shaders: 1,
            texture_bytes: 3 << 20,
            mesh_bytes: 5 << 20,
            target_bytes: 7 << 20,
            buffer_bytes: 512 << 10,
            ..RenderStats::default()
        };
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(frame(1), GameLoad::default());
        profiler.record_render(RenderCost {
            stats,
            lights: 8,
            ..RenderCost::default()
        });
        assert_graphics_tab_shows(&mut profiler, &stats);
        let text = shown_text(&mut profiler);
        assert!(text.contains("Lights\n8"), "{text}");
        assert!(!text.contains("Bodies"), "the Game tab's rows stay there");

        // A newer frame's counts replace them.
        let busier = RenderStats {
            draw_calls: 90,
            triangles: 9_000,
            lod_items: [0, 0, 12, 0],
            ..stats
        };
        profiler.record_game(frame(1), GameLoad::default());
        profiler.record_render(RenderCost {
            stats: busier,
            ..RenderCost::default()
        });
        assert_graphics_tab_shows(&mut profiler, &busier);

        profiler.tab = Tab::Game;
        let text = shown_text(&mut profiler);
        assert!(
            text.contains("Bodies") && !text.contains("Draw calls"),
            "{text}"
        );
    }

    #[test]
    fn shader_messages_are_listed_and_kept_across_plays() {
        let error = ShaderError {
            material: "assets/materials/broken.material.json".to_owned(),
            line: Some(4),
            column: Some(3),
            message: "expected `;`".to_owned(),
        };
        let mut profiler = Profiler {
            tab: Tab::Graphics,
            ..Profiler::default()
        };
        assert!(shown_text(&mut profiler).contains("none"));
        // Reported in edit mode, before Play.
        profiler.record_shader_errors(std::slice::from_ref(&error));
        let text = shown_text(&mut profiler);
        assert!(text.contains(&error.to_string()), "{text}");
        profiler.start();
        profiler.record_game(frame(1), GameLoad::default());
        let text = shown_text(&mut profiler);
        assert!(text.contains(&error.to_string()), "{text}");
        assert_eq!(profiler.tab, Tab::Graphics, "Play keeps the tab");
        // Only the newest are kept.
        for _ in 0..SHADER_MESSAGES * 2 {
            profiler.record_shader_errors(std::slice::from_ref(&error));
        }
        assert_eq!(profiler.shader_messages.len(), SHADER_MESSAGES);
    }

    #[test]
    fn faces_are_listed_by_lod_only_when_there_are_some() {
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(frame(1), GameLoad::default());
        assert!(!shown_text(&mut profiler).contains("Controls moving"));
        let faces = axcenity_anim::FaceStats {
            faces: [2, 1, 0, 3],
            evaluated: 2,
            controls: 90,
            time: Duration::from_micros(40),
        };
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(FrameCost { faces, ..frame(2) }, GameLoad::default());
        let text = shown_text(&mut profiler);
        for shown in [
            "FACES",
            "Full",
            "Reduced",
            "Off",
            "Worked out",
            "Controls moving",
            "90",
        ] {
            assert!(text.contains(shown), "`{shown}` in {text}");
        }
        assert!(!text.contains("Expressions only"), "{text}");
    }

    #[test]
    fn posing_time_is_listed_by_thread_only_when_there_is_some() {
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(frame(1), GameLoad::default());
        assert!(
            !shown_text(&mut profiler)
                .to_lowercase()
                .contains("posing by thread")
        );

        let times = vec![
            ("main".to_owned(), Duration::from_micros(300)),
            ("anim 0".to_owned(), Duration::from_millis(2)),
            ("anim 3".to_owned(), Duration::from_millis(1)),
        ];
        let posing = PosingThreads::of(&times);
        assert_eq!(posing.0[0], Duration::from_micros(300));
        assert_eq!(posing.0[1], Duration::from_millis(2));
        assert_eq!(posing.0[4], Duration::from_millis(1));
        // A thread past the slots counts in the last.
        let many = PosingThreads::of(&vec![("anim 40".to_owned(), Duration::from_millis(1))]);
        assert_eq!(many.0[PosingThreads::SLOTS - 1], Duration::from_millis(1));

        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(FrameCost { posing, ..frame(4) }, GameLoad::default());
        let text = shown_text(&mut profiler);
        assert!(text.to_lowercase().contains("posing by thread"), "{text}");
        assert!(text.contains("Main thread"), "{text}");
        assert!(text.contains("Thread 1"), "{text}");
        assert!(text.contains("Thread 4"), "{text}");
        assert!(!text.contains("Thread 2"), "{text}");
    }

    #[test]
    fn every_tab_fits_a_narrow_column() {
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_memory(breakdown());
        profiler.record_game(frame(1), GameLoad::default());
        profiler.record_render(timed_render(2));
        profiler.record_shader_errors(&[ShaderError {
            material: "assets/materials/AVeryLongMaterialName.material.json".to_owned(),
            line: Some(12),
            column: None,
            message: "no definition in scope for identifier: `scrolled_uv_coordinates`".to_owned(),
        }]);
        profiler.scripts.recording = true;
        profiler.record_scripts(script_profile());
        for _ in 0..2 {
            profiler.start_recording();
            for _ in 0..3 {
                profiler.record_game(frame(1), GameLoad::default());
                profiler.record_render(timed_render(2));
            }
            profiler.stop_recording();
        }
        profiler.usage = axcenity_usage::Monitor::with_readings(usage::fixed_readings());
        let snapshots = std::env::var_os("AXCENITY_SNAPSHOTS").map(std::path::PathBuf::from);
        let size = egui::vec2(260.0, 1400.0);
        for (tab, name) in [
            (Tab::Game, "game"),
            (Tab::Scripts, "scripts"),
            (Tab::Graphics, "graphics"),
            (Tab::Memory, "memory"),
            (Tab::Reports, "reports"),
            (Tab::Usage, "usage"),
        ] {
            profiler.tab = tab;
            let mut fit = None;
            let mut draw = |ui: &mut egui::Ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let room = ui.max_rect();
                    profiler.show(ui);
                    fit = Some((ui.min_rect(), room));
                });
            };
            let ctx = theme::test_context();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let _ = crate::theme::run(&ctx, input, |ui| draw(ui));
            }
            if let Some(folder) = &snapshots {
                let path = folder.join(format!("profiler-{name}.png"));
                crate::snapshot::snapshot(&path, size, vec![Vec::new(); 3], &mut draw);
            }
            let (used, room) = fit.expect("the panel was drawn");
            assert!(
                used.width() <= room.width() + 0.5,
                "{tab:?} drew {} points wide in {}",
                used.width(),
                room.width()
            );
        }
    }

    #[test]
    fn the_usage_tab_graphs_the_editor_and_the_computer_in_or_out_of_play() {
        let mut profiler = Profiler {
            tab: Tab::Usage,
            usage: axcenity_usage::Monitor::with_readings(usage::fixed_readings()),
            ..Profiler::default()
        };
        // Not playing: Usage reads anyway.
        let texts = shown_texts(&mut profiler).join("\n");
        // Section titles are drawn in capitals.
        for title in ["CPU", "MEMORY", "GPU", "VIDEO MEMORY", "DISK"] {
            assert!(texts.contains(title), "no {title} section in:\n{texts}");
        }
        assert!(texts.contains("Whole computer"), "{texts}");
        // The newest figures, under the graphs.
        assert!(texts.contains("2.00 GB"), "the editor's memory:\n{texts}");
        assert!(texts.contains("18.00 GB of 64.00 GB"), "{texts}");
        assert!(
            texts.contains("2.50 GB"),
            "the editor's video memory:\n{texts}"
        );
        // The renderer's own count only comes with Play's frames.
        assert!(texts.contains("during Play"), "{texts}");
        // What the system doesn't say is said, not guessed.
        if !cfg!(target_os = "macos") {
            assert!(
                texts.contains("not reported here (card has 16.00 GB)"),
                "{texts}"
            );
        }
        // Play doesn't reset it.
        profiler.start();
        assert_eq!(
            profiler.usage.readings().len(),
            usage::fixed_readings().len()
        );
        profiler.tab = Tab::Usage;
        let texts = shown_texts(&mut profiler).join("\n");
        assert!(texts.contains("2.00 GB"), "{texts}");
    }

    #[test]
    fn a_recording_is_saved_in_the_project_and_compared_with_the_one_before() {
        let project = std::env::temp_dir().join(format!("axcenity-reports-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        let mut profiler = Profiler::default();
        profiler.set_project(Some(&project), "Bench");
        // Record does nothing outside Play.
        profiler.start_recording();
        assert!(!profiler.is_recording());

        profiler.start();
        let record = |profiler: &mut Profiler, frames: usize| {
            profiler.start_recording();
            assert!(profiler.is_recording());
            for _ in 0..frames {
                profiler.record_game(frame(1), GameLoad::default());
                profiler.record_render(timed_render(2));
            }
        };
        // One frame has no interval to time: no report, and nothing saved.
        record(&mut profiler, 1);
        assert!(profiler.stop_recording().is_none());
        assert!(profiler.reports.saved.is_empty());

        record(&mut profiler, 4);
        let first = profiler.stop_recording().unwrap();
        assert_eq!((first.frames, first.source.project.as_str()), (4, "Bench"));
        let folder = project.join(capture::REPORTS_FOLDER);
        let files = |extension: &str| {
            std::fs::read_dir(&folder)
                .unwrap()
                .filter(|entry| entry.as_ref().unwrap().path().extension().unwrap() == extension)
                .count()
        };
        assert_eq!((files("json"), files("md")), (1, 1));

        // Stop ends a recording and saves it too; it's shown against the
        // first.
        record(&mut profiler, 3);
        profiler.stop();
        assert!(!profiler.is_recording());
        assert_eq!(profiler.reports.saved.len(), 2);
        assert_eq!(
            (profiler.reports.shown, profiler.reports.baseline),
            (Some(1), Some(0))
        );

        // Opening the project again reads both back.
        let mut reopened = Profiler::default();
        reopened.set_project(Some(&project), "Bench");
        assert_eq!(reopened.reports.saved.len(), 2);
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn the_live_readings_and_a_recordings_report_agree_on_the_gpu_and_draws() {
        let project = std::env::temp_dir().join(format!("axcenity-agree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&project);
        let mut profiler = Profiler::default();
        profiler.set_project(Some(&project), "Bench");
        profiler.start();
        profiler.start_recording();
        // Sixty frames (inside both windows): the GPU's readings come back
        // every other frame and stand in between, alternating 4 and 10 ms,
        // and every third frame isn't drawn at all.
        let mut readings = 0;
        for index in 0..60_u64 {
            profiler.record_game(frame(1), GameLoad::default());
            if index % 3 == 2 {
                continue;
            }
            if index % 2 == 0 {
                readings += 1;
            }
            let mut render = timed_render(if readings % 2 == 0 { 9 } else { 3 });
            render.stats.gpu_readings = readings;
            render.stats.draw_calls = 200;
            profiler.record_render(render);
        }
        let live = profiler.summary().unwrap();
        let report = profiler.stop_recording().unwrap().clone();
        let live_gpu = live.gpu.unwrap().as_secs_f64() * 1000.0;
        assert!(
            (live_gpu - report.gpu_ms.unwrap()).abs() < 1e-6,
            "live {live_gpu} ms, report {:?}",
            report.gpu_ms
        );
        assert!((live_gpu - 7.0).abs() < 0.5, "{live_gpu}");
        assert_eq!(report.counts[0].median, u64::from(live.stats.draw_calls));
        // The graph keeps ten seconds, more than the readings' two.
        for _ in 0..GRAPH_FRAMES + 10 {
            profiler.record_game(frame(1), GameLoad::default());
        }
        assert_eq!(profiler.summary().unwrap().history.len(), GRAPH_FRAMES);
        assert_eq!(profiler.samples.len(), WINDOW);
        let _ = std::fs::remove_dir_all(&project);
    }

    /// A breakdown with every row different, and more classes than are
    /// listed.
    fn breakdown() -> MemoryBreakdown {
        use axcenity_core::ClassName;
        use axcenity_core::memory::{InstanceMemory, MemoryUse};
        let used = |count, megabytes: usize| MemoryUse {
            count,
            bytes: megabytes << 20,
        };
        let classes: Vec<_> = ClassName::ALL
            .iter()
            .filter(|class| !class.is_service())
            .take(MEMORY_CLASSES + 3)
            .enumerate()
            .map(|(index, &class)| (class, used(100 - index, 40 - index)))
            .collect();
        MemoryBreakdown {
            lua: 3 << 20,
            instances: InstanceMemory {
                total: used(10_234, 21),
                classes,
            },
            models: used(4, 50),
            textures: used(12, 300),
            lighting: used(2, 9),
            sounds: used(6, 17),
            physics: used(10_001, 8),
        }
    }

    #[test]
    fn the_memory_tab_lists_each_kind_and_the_biggest_classes() {
        use axcenity_core::ClassName;
        let mut profiler = Profiler::default();
        assert!(!profiler.memory_due(), "not playing");
        profiler.start();
        assert!(profiler.memory_due(), "the first frame");
        profiler.record_memory(breakdown());
        profiler.record_game(frame(1), GameLoad::default());
        assert!(!profiler.memory_due(), "every few frames");
        profiler.record_render(RenderCost {
            stats: RenderStats {
                texture_bytes: 64 << 20,
                mesh_bytes: 32 << 20,
                ..RenderStats::default()
            },
            ..RenderCost::default()
        });
        profiler.tab = Tab::Memory;
        let text = shown_text(&mut profiler);
        for line in [
            "GPU\n96.0 MB",
            "Game (counted)\n408.0 MB",
            "Lua\n3.0 MB",
            "Instances\n21.0 MB (10,234)",
            "Models\n50.0 MB (4)",
            "Textures\n300.0 MB (12)",
            "Sky and probes\n9.0 MB (2)",
            "Sounds\n17.0 MB (6)",
            "Physics\n8.0 MB (10,001)",
            "Other classes\n3",
        ] {
            assert!(text.contains(line), "{line:?} in {text}");
        }
        let first = ClassName::ALL.iter().find(|c| !c.is_service()).unwrap();
        assert!(
            text.contains(&format!("{}\n40.0 MB (100)", first.as_str())),
            "{text}"
        );

        // Stopped, the last breakdown stays and no new one is taken.
        profiler.stop();
        assert!(!profiler.memory_due());
        profiler.record_memory(MemoryBreakdown::default());
        assert_eq!(profiler.breakdown(), Some(&breakdown()));
    }

    #[test]
    fn the_memory_tab_keeps_peaks_changes_and_warns_over_budget_once() {
        let mut profiler = Profiler::default();
        profiler.set_budget(MemoryBudget {
            game_mb: Some(1024),
            lua_mb: Some(4),
            textures_mb: None,
        });
        profiler.start();
        assert_eq!(profiler.budget().lua_mb, Some(4), "kept across Plays");
        profiler.record_game(frame(1), GameLoad::default());
        profiler.record_memory(breakdown());
        assert!(
            profiler.take_warnings().is_empty(),
            "3 MB of Lua is in budget"
        );

        let mut bigger = breakdown();
        bigger.lua = 6 << 20;
        profiler.record_memory(bigger.clone());
        let warnings = profiler.take_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("Lua is 6.0 MB, over its 4 MB budget"));
        profiler.record_memory(bigger);
        assert!(profiler.take_warnings().is_empty(), "once a Play");

        // Lua fell back, but its peak stays.
        profiler.record_memory(breakdown());
        profiler.tab = Tab::Memory;
        let text = shown_text(&mut profiler);
        for line in [
            "Peak this Play\n411.0 MB",
            "SINCE PLAY STARTED",
            "Lua\nno change, peak 6.0 MB",
            "BUDGET",
            "Game\n408.0 MB of 1024 MB",
            "Lua\n3.0 MB of 4 MB",
        ] {
            assert!(text.contains(line), "{line:?} in {text}");
        }
        assert!(!text.contains("Textures\n300.0 MB of"), "no texture budget");
        assert_eq!(profiler.memory_history.len(), 4);

        // The next Play starts again and may warn again.
        profiler.stop();
        profiler.start();
        assert_eq!(profiler.peak_total, 0);
        assert!(profiler.memory_history.is_empty());
        let mut bigger = breakdown();
        bigger.lua = 5 << 20;
        profiler.record_memory(bigger);
        assert_eq!(profiler.take_warnings().len(), 1);
    }

    #[test]
    fn a_change_reads_with_its_sign() {
        assert_eq!(change(3 << 20, 1 << 20), "+2.0 MB");
        assert_eq!(change(1 << 19, 1 << 20), "-512 KB");
        assert_eq!(change(7, 7), "no change");
    }

    /// A world of `parts` parts in a row in front of the camera.
    fn world_of(parts: usize) -> axcenity_core::World {
        use axcenity_core::{ClassName, Value, Vector3};
        let mut world = axcenity_core::World::new();
        for index in 0..parts {
            let part = world.create(ClassName::Part).unwrap();
            let x = index as f32 * 3.0 - 10.0;
            world
                .set_property(part, "Position", Value::Vector3(Vector3::new(x, 0.0, 0.0)))
                .unwrap();
            world.set_parent(part, Some(world.workspace())).unwrap();
        }
        world
    }

    #[test]
    fn the_graphics_tab_follows_the_renderers_stats_as_the_scene_changes() {
        let instance = axcenity_render::adapters::instance();
        let Some((device, queue)) =
            pollster::block_on(axcenity_render::adapters::adapter(&instance, None))
                .ok()
                .and_then(|adapter| {
                    pollster::block_on(adapter.request_device(&Default::default())).ok()
                })
        else {
            eprintln!("skipped: no graphics adapter on this machine");
            return;
        };
        let mut renderer = axcenity_render::TextureRenderer::new(&device, &queue, 160, 90);
        // Parts need no files: an empty project folder.
        let assets = axcenity_assets::Assets::new(std::path::Path::new("no project"));
        let camera = axcenity_render::Camera {
            position: axcenity_render::glam::Vec3::new(0.0, 6.0, 25.0),
            look_at: axcenity_render::glam::Vec3::ZERO,
            fov_y_degrees: 70.0,
        };
        let mut profiler = Profiler::default();
        profiler.start();
        let mut shown = Vec::new();
        for parts in [1, 6] {
            let list = axcenity_scene::build_draw_list(&world_of(parts), &assets, camera);
            renderer.render(&list).unwrap();
            let stats = renderer.stats();
            profiler.record_game(frame(1), GameLoad::default());
            profiler.record_render(RenderCost {
                lights: list.lights.len(),
                stats,
                ..RenderCost::default()
            });
            assert_graphics_tab_shows(&mut profiler, &stats);
            shown.push(stats);
        }
        let [one, six] = [shown[0], shown[1]];
        assert_eq!((one.items_drawn, six.items_drawn), (1, 6));
        assert!(six.triangles > one.triangles && six.vertices > one.vertices);
    }

    #[test]
    fn numbers_read_as_people_write_them() {
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(999), "999");
        assert_eq!(bytes(512 * 1024), "512 KB");
        assert_eq!(bytes(3 * 1024 * 1024 / 2), "1.5 MB");
        assert_eq!(millis(Duration::from_micros(1500)), "1.50 ms");
    }

    #[test]
    fn the_network_section_shows_each_clients_ping_bandwidth_and_loss() {
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.record_game(FrameCost::default(), GameLoad::default());
        profiler.record_network(vec![NetworkRow {
            player: "Player2".to_owned(),
            ping: 0.302,
            sent: 21_000.0,
            received: 4_000.0,
            loss: 0.098,
            instances: 412,
        }]);
        let ctx = crate::theme::test_context();
        let mut texts = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(260.0, 2000.0),
                )),
                ..Default::default()
            };
            let output = crate::theme::run(&ctx, input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| profiler.show(ui));
            });
            texts = output
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
        }
        for expected in ["NETWORK", "Player2", "302 ms ping", "9.8%", "412"] {
            assert!(
                texts.iter().any(|t| t == expected),
                "{expected} in {texts:?}"
            );
        }
    }

    fn script_profile() -> axcenity_script::ScriptProfile {
        use axcenity_script::{FunctionCost, ScriptProfile, WorkCost, WorkKind};
        let work = |kind, what: &str, function: Option<&str>, line, calls, ms| WorkCost {
            kind,
            what: what.to_owned(),
            function: function.map(str::to_owned),
            path: "scripts/a-rather-long-script-name.server.lua".to_owned(),
            line,
            calls,
            resumes: calls,
            time: Duration::from_millis(ms),
            longest: Duration::from_millis(ms / calls.max(1) as u64 + 1),
            client: false,
        };
        let function = |name: Option<&str>, line, hottest_line, own, with| FunctionCost {
            name: name.map(str::to_owned),
            path: "scripts/a-rather-long-script-name.server.lua".to_owned(),
            line,
            self_time: Duration::from_millis(own),
            total_time: Duration::from_millis(with),
            hottest_line,
            client: false,
        };
        ScriptProfile {
            work: vec![
                work(
                    WorkKind::Handler,
                    "RunService.Heartbeat",
                    Some("updateEnemies"),
                    12,
                    120,
                    84,
                ),
                work(
                    WorkKind::Handler,
                    "CoinPart.Touched",
                    Some("collect"),
                    30,
                    9,
                    6,
                ),
                work(WorkKind::Task, "task.spawn", Some("spawnWave"), 44, 1, 3),
                work(
                    WorkKind::Script,
                    "a-rather-long-script-name.server.lua",
                    None,
                    0,
                    1,
                    2,
                ),
            ],
            functions: vec![
                function(Some("findPath"), 60, 71, 70, 74),
                function(Some("updateEnemies"), 12, 18, 9, 83),
                function(None, 30, 31, 5, 5),
            ],
            total: Duration::from_millis(95),
        }
    }

    #[test]
    fn the_scripts_tab_lists_the_costliest_handlers_and_functions_and_opens_them() {
        let mut profiler = Profiler::default();
        profiler.start();
        profiler.tab = Tab::Scripts;
        let text = shown_text(&mut profiler);
        assert!(text.contains("Press Record"), "{text}");
        assert!(!profiler.scripts_recording());

        profiler.scripts.recording = true;
        assert!(profiler.scripts_recording() && profiler.scripts_due());
        profiler.record_scripts(script_profile());
        assert!(!profiler.scripts_due(), "fetched just now");
        let texts = shown_texts(&mut profiler);
        for expected in [
            "RunService.Heartbeat",
            "84.00 ms · 88% of script time · 0.70 ms a call",
            "CoinPart.Touched",
        ] {
            assert!(
                texts.iter().any(|t| t == expected),
                "{expected} in {texts:?}"
            );
        }
        profiler.scripts.view = scripts::ScriptView::Functions;
        let texts = shown_texts(&mut profiler);
        for expected in [
            "findPath",
            "function on line 30",
            "70.00 ms own (74%) · 74.00 ms with calls",
        ] {
            assert!(
                texts.iter().any(|t| t == expected),
                "{expected} in {texts:?}"
            );
        }
        assert!(
            texts.iter().any(|t| t.contains("busiest line 71")),
            "{texts:?}"
        );

        // Recording carries over to the next Play, with nothing recorded.
        profiler.stop();
        assert!(!profiler.scripts_recording(), "not while stopped");
        profiler.start();
        assert!(profiler.scripts_recording());
        assert!(profiler.scripts.profile.work.is_empty());
    }
}
