//! The Profiler's recordings (performance initiative PI-2): Record keeps
//! every Play frame's readings, and stopping makes an
//! `axcenity_perf_report::Report` of them, the format every `--bench` host
//! writes too: the same frame-rate numbers `--bench` prints, the CPU by
//! step, the GPU by pass, draws and memory, with the machine, the card, the
//! build, the graphics settings and the viewport's size. Reports are saved
//! as JSON, CSV and Markdown in the project's `.axcenity/profiles/`, which
//! packing leaves out.

use std::time::Duration;

use axcenity_perf_report::{Context, Count, Measured, Report, Resolution, Scaling, Timing};
use axcenity_render::{FramePass, GraphicsSettings, RenderStats};

use super::{FrameCost, RenderCost};

/// The most frames a recording keeps: ten minutes at 60 a second. A longer
/// recording stops keeping frames and its report says so.
pub const MAX_FRAMES: usize = 60 * 60 * 10;
/// Where reports are kept, inside the project's folder.
pub const REPORTS_FOLDER: &str = ".axcenity/profiles";

/// One recorded frame.
#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    interval: Option<Duration>,
    game: FrameCost,
    render_cpu: Duration,
    gpu: Option<Duration>,
    passes: [Option<Duration>; FramePass::COUNT],
    draw_calls: u32,
    triangles: u64,
    /// Whether the viewport drew it: only drawn frames have counts.
    drawn: bool,
}

/// A recording in progress.
#[derive(Debug, Default)]
pub struct Capture {
    frames: Vec<Frame>,
    /// Frames played past [`MAX_FRAMES`], not kept.
    dropped: usize,
    /// The largest process memory read while recording.
    memory_peak: Option<usize>,
    /// The graphics settings and viewport size when recording started.
    setup: Option<(GraphicsSettings, (u32, u32))>,
    /// Whether they changed while recording.
    setup_changed: bool,
    /// The GPU readings counted so far, so each is counted once, as the
    /// live tabs and `--bench` count them.
    gpu_readings: u64,
    /// Frames under the game's loading screen, left out: it draws the
    /// screen alone, quickly, and would stand for the world in the report.
    loading: usize,
    /// Whether the newest frame was one of them, so its drawing is left
    /// out too.
    skipping: bool,
}

impl Capture {
    /// A game frame, `interval` after the one before.
    pub fn record_game(&mut self, game: FrameCost, interval: Option<Duration>) {
        self.skipping = false;
        if self.frames.len() == MAX_FRAMES {
            self.dropped += 1;
            return;
        }
        self.frames.push(Frame {
            interval,
            game,
            ..Frame::default()
        });
    }

    /// A game frame under the loading screen: not kept.
    pub fn skip_loading(&mut self) {
        self.loading += 1;
        self.skipping = true;
    }

    /// The viewport drew the frame last recorded.
    pub fn record_render(&mut self, render: &RenderCost) {
        if self.dropped > 0 || self.skipping {
            return;
        }
        if let Some(frame) = self.frames.last_mut() {
            frame.render_cpu = render.cpu;
            if super::fresh_gpu(&render.stats, self.gpu_readings) {
                frame.gpu = render.stats.gpu_time;
                frame.passes = pass_times(&render.stats);
            }
            self.gpu_readings = self.gpu_readings.max(render.stats.gpu_readings);
            frame.draw_calls = render.stats.draw_calls;
            frame.triangles = render.stats.triangles;
            frame.drawn = true;
        }
    }

    /// The process's memory as last read.
    pub fn record_memory(&mut self, bytes: Option<usize>) {
        if let Some(bytes) = bytes {
            self.memory_peak = Some(self.memory_peak.map_or(bytes, |peak| peak.max(bytes)));
        }
    }

    /// What the viewport drew with this frame: its graphics settings and
    /// size in pixels.
    pub fn record_setup(&mut self, graphics: &GraphicsSettings, size: (u32, u32)) {
        match &self.setup {
            None => self.setup = Some((graphics.clone(), size)),
            Some((first, first_size)) => {
                self.setup_changed |= first != graphics || *first_size != size;
            }
        }
    }

    pub fn frames(&self) -> usize {
        self.frames.len() + self.dropped
    }

    /// The time recorded so far.
    pub fn seconds(&self) -> f64 {
        self.frames
            .iter()
            .filter_map(|frame| frame.interval)
            .sum::<Duration>()
            .as_secs_f64()
    }

    /// The report of what was recorded, or `None` with too few frames to
    /// time (two at least, for one interval).
    pub fn report(&self, mut context: Context) -> Option<Report> {
        let intervals: Vec<Duration> = self.frames.iter().filter_map(|f| f.interval).collect();
        let count = self.frames.len() as f64;
        let mean = |time: &dyn Fn(&Frame) -> Duration| {
            self.frames.iter().map(time).sum::<Duration>().as_secs_f64() * 1000.0 / count
        };
        let step = |name: &str, time: &dyn Fn(&Frame) -> Duration| Timing {
            name: name.to_owned(),
            mean_ms: mean(time),
        };
        let gpu: Vec<Duration> = self.frames.iter().filter_map(|f| f.gpu).collect();
        let passes = FramePass::ALL
            .iter()
            .enumerate()
            .filter_map(|(index, pass)| {
                let times: Vec<Duration> =
                    self.frames.iter().filter_map(|f| f.passes[index]).collect();
                Some(Timing {
                    name: pass.label().to_owned(),
                    mean_ms: mean_of(&times)?,
                })
            })
            .collect();
        let median = |values: &mut Vec<u64>| {
            values.sort_unstable();
            values.get(values.len() / 2).copied().unwrap_or(0)
        };
        // Counts from the frames the viewport drew: one it didn't has none.
        let drawn = || self.frames.iter().filter(|f| f.drawn);
        let mut draws: Vec<u64> = drawn().map(|f| u64::from(f.draw_calls)).collect();
        let mut triangles: Vec<u64> = drawn().map(|f| f.triangles).collect();
        if let Some((graphics, (width, height))) = &self.setup {
            let render_scale = f64::from(graphics.render_scale());
            context.resolution = Some(Resolution {
                width: *width,
                height: *height,
                render_scale,
                scaling: if (render_scale - 1.0).abs() < 1e-6 {
                    Scaling::Native
                } else {
                    Scaling::Fixed
                },
            });
            context.graphics = serde_json::to_value(graphics).ok();
        }
        if self.memory_peak.is_some() {
            context
                .notes
                .push("Memory is the process's largest reading while recording".to_owned());
        }
        if self.loading > 0 {
            context.notes.push(format!(
                "{} frames under the game's loading screen are left out",
                self.loading
            ));
        }
        if self.setup_changed {
            context.notes.push(
                "The graphics settings or the viewport's size changed while recording: these \
                 are the ones it started with"
                    .to_owned(),
            );
        }
        let measured = Measured {
            frames: self.frames(),
            frames_not_kept: self.dropped,
            cpu_ms: mean(&|f| f.game.total + f.render_cpu),
            steps: vec![
                step("scripts", &|f| f.game.scripts),
                step("physics", &|f| f.game.physics),
                step("animation", &|f| f.game.animation),
                step("audio", &|f| f.game.audio),
                step("drawing", &|f| f.render_cpu),
            ],
            gpu_ms: mean_of(&gpu),
            passes,
            counts: vec![
                Count {
                    name: "Draw calls".to_owned(),
                    median: median(&mut draws),
                },
                Count {
                    name: "Triangles".to_owned(),
                    median: median(&mut triangles),
                },
            ],
            memory_peak_bytes: self.memory_peak.map(|bytes| bytes as u64),
            intervals,
        };
        Report::new(context, measured)
    }
}

fn pass_times(stats: &RenderStats) -> [Option<Duration>; FramePass::COUNT] {
    std::array::from_fn(|index| stats.pass_time(FramePass::ALL[index]))
}

fn mean_of(times: &[Duration]) -> Option<f64> {
    (!times.is_empty())
        .then(|| times.iter().sum::<Duration>().as_secs_f64() * 1000.0 / times.len() as f64)
}

#[cfg(test)]
mod tests {
    use axcenity_perf_report::Source;

    use super::*;

    fn context() -> Context {
        Context::now(Source::current("editor Play", "Bench", "Main"))
    }

    /// `count` frames `ms` long each, with `slow` of them `slow_ms`.
    fn capture(count: usize, ms: u64, slow: usize, slow_ms: u64) -> Capture {
        let mut capture = Capture::default();
        for index in 0..count {
            let length = if index < slow { slow_ms } else { ms };
            let cost = FrameCost {
                physics: Duration::from_millis(2),
                scripts: Duration::from_millis(1),
                total: Duration::from_millis(4),
                ..FrameCost::default()
            };
            capture.record_game(cost, (index > 0).then(|| Duration::from_millis(length)));
            let mut stats = RenderStats {
                draw_calls: 100,
                triangles: 50_000,
                gpu_time: Some(Duration::from_millis(3)),
                ..RenderStats::default()
            };
            stats.pass_times[0] = Some(Duration::from_millis(1));
            capture.record_render(&RenderCost {
                cpu: Duration::from_millis(1),
                stats,
                ..RenderCost::default()
            });
            capture.record_memory(Some(100_000_000 + index));
        }
        capture
    }

    #[test]
    fn a_recording_reports_what_each_frame_cost() {
        // The first frame has no interval, so frames 1 to 10 are the slow
        // ones: 1,000 intervals, 10 of 40 ms and 990 of 10 ms.
        let report = capture(1001, 10, 11, 40).report(context()).unwrap();
        assert!((report.pacing.low_1pct_fps - 25.0).abs() < 1e-6);
        assert!((report.pacing.median_fps - 100.0).abs() < 1e-6);
        let step = |name: &str| {
            report
                .steps
                .iter()
                .find(|step| step.name == name)
                .unwrap()
                .mean_ms
        };
        assert!((step("physics") - 2.0).abs() < 1e-9);
        assert!((step("drawing") - 1.0).abs() < 1e-9);
        assert!((report.cpu_ms - 5.0).abs() < 1e-9);
        assert_eq!(report.gpu_ms, Some(3.0));
        assert_eq!(report.passes.len(), 1);
        assert_eq!(
            (report.counts[0].median, report.counts[1].median),
            (100, 50_000)
        );
        assert_eq!(report.memory_peak_bytes, Some(100_001_000));
        assert_eq!(report.frames, 1001);
        assert!((report.seconds - 10.3).abs() < 1e-9);
        assert_eq!(report.source.host, "editor Play");
    }

    #[test]
    fn too_few_frames_make_no_report() {
        assert!(Capture::default().report(context()).is_none());
        assert!(capture(1, 10, 0, 0).report(context()).is_none());
        assert!(capture(2, 10, 0, 0).report(context()).is_some());
    }

    #[test]
    fn a_long_recording_stops_keeping_frames_and_says_so() {
        let mut long = Capture::default();
        for _ in 0..MAX_FRAMES + 5 {
            long.record_game(FrameCost::default(), Some(Duration::from_millis(16)));
        }
        let report = long.report(context()).unwrap();
        assert_eq!((report.frames, report.frames_not_kept), (MAX_FRAMES + 5, 5));
        assert!(report.markdown(None).contains("past the recording's limit"));
    }

    #[test]
    fn frames_under_the_loading_screen_are_left_out_and_noted() {
        let mut recording = Capture::default();
        // Many quick loading frames drawing a dozen quads...
        for _ in 0..300 {
            recording.skip_loading();
            recording.record_render(&RenderCost {
                stats: RenderStats {
                    draw_calls: 12,
                    ..RenderStats::default()
                },
                ..RenderCost::default()
            });
        }
        // ...then the world.
        let world = capture(100, 16, 0, 0);
        for frame in &world.frames {
            recording.record_game(frame.game, frame.interval);
            recording.record_render(&RenderCost {
                stats: RenderStats {
                    draw_calls: frame.draw_calls,
                    ..RenderStats::default()
                },
                ..RenderCost::default()
            });
        }
        let report = recording.report(context()).unwrap();
        assert_eq!((report.frames, report.counts[0].median), (100, 100));
        assert!(
            report
                .notes
                .iter()
                .any(|note| note.starts_with("300 frames under")),
            "{:?}",
            report.notes
        );
    }

    #[test]
    fn the_settings_and_size_drawn_with_go_in_the_report() {
        let mut recording = capture(3, 10, 0, 0);
        let mut graphics = GraphicsSettings {
            render_scale: Some(0.5),
            ..GraphicsSettings::default()
        };
        recording.record_setup(&graphics, (1280, 720));
        recording.record_setup(&graphics, (1280, 720));
        let report = recording.report(context()).unwrap();
        let resolution = report.resolution.unwrap();
        assert_eq!((resolution.width, resolution.height), (1280, 720));
        assert_eq!(resolution.scaling, Scaling::Fixed);
        assert!((resolution.render_scale - 0.5).abs() < 1e-6);
        assert_eq!(report.graphics, serde_json::to_value(&graphics).ok());
        assert_eq!(report.notes.len(), 1, "{:?}", report.notes);

        graphics.render_scale = None;
        recording.record_setup(&graphics, (1280, 720));
        let report = recording.report(context()).unwrap();
        assert_eq!(report.resolution.unwrap().scaling, Scaling::Fixed);
        assert!(report.notes[1].contains("changed while recording"));
    }
}
