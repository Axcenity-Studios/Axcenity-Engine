//! The Profiler's recordings (performance initiative PI-2): Record keeps
//! every Play frame's readings, and stopping makes a [`Report`] of them: the
//! same frame-rate numbers `--bench` prints (average, median, 1% and 0.1%
//! lows, spread, percentiles; through `core::bench`), the CPU by step, the
//! GPU by pass, draws and memory. A report is saved as JSON (to compare
//! later) and Markdown (to read or share) in the project's
//! `.axcenity/profiles/`, which packing leaves out. [`Report::compare`]
//! says what changed against an earlier report, and which changes pass the
//! initiative's regression thresholds.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axcenity_core::bench::{Bound, FramePacing};
use axcenity_render::{FramePass, RenderStats};
use serde::{Deserialize, Serialize};

use super::{FrameCost, RenderCost};

/// The report file's format; a newer one isn't read.
pub const REPORT_FORMAT: u32 = 1;
/// The most frames a recording keeps: ten minutes at 60 a second. A longer
/// recording stops keeping frames and its report says so.
pub const MAX_FRAMES: usize = 60 * 60 * 10;
/// Where reports are kept, inside the project's folder.
pub const REPORTS_FOLDER: &str = ".axcenity/profiles";

/// A median frame rate this much lower (as a share) is a regression.
pub const MEDIAN_REGRESSION: f64 = 0.03;
/// A 1% or 0.1% low this much lower is a regression.
pub const LOW_REGRESSION: f64 = 0.05;
/// Memory this much higher is a regression.
pub const MEMORY_REGRESSION: f64 = 0.05;
/// Any other reading this much worse is marked worse (not a regression).
pub const WORSE: f64 = 0.03;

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
}

/// A recording in progress.
#[derive(Debug, Default)]
pub struct Capture {
    frames: Vec<Frame>,
    /// Frames played past [`MAX_FRAMES`], not kept.
    dropped: usize,
    /// The largest process memory read while recording.
    memory_peak: Option<usize>,
}

impl Capture {
    /// A game frame, `interval` after the one before.
    pub fn record_game(&mut self, game: FrameCost, interval: Option<Duration>) {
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

    /// The viewport drew the frame last recorded.
    pub fn record_render(&mut self, render: &RenderCost) {
        if self.dropped > 0 {
            return;
        }
        if let Some(frame) = self.frames.last_mut() {
            frame.render_cpu = render.cpu;
            frame.gpu = render.stats.gpu_time;
            frame.passes = pass_times(&render.stats);
            frame.draw_calls = render.stats.draw_calls;
            frame.triangles = render.stats.triangles;
        }
    }

    /// The process's memory as last read.
    pub fn record_memory(&mut self, bytes: Option<usize>) {
        if let Some(bytes) = bytes {
            self.memory_peak = Some(self.memory_peak.map_or(bytes, |peak| peak.max(bytes)));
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
    pub fn report(&self, about: About) -> Option<Report> {
        let intervals: Vec<Duration> = self.frames.iter().filter_map(|f| f.interval).collect();
        let pacing = FramePacing::of(&intervals)?;
        let mut sorted_ms: Vec<f64> = intervals.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        sorted_ms.sort_by(f64::total_cmp);
        let count = self.frames.len() as f64;
        let mean = |time: &dyn Fn(&Frame) -> Duration| {
            self.frames.iter().map(time).sum::<Duration>().as_secs_f64() * 1000.0 / count
        };
        let gpu: Vec<Duration> = self.frames.iter().filter_map(|f| f.gpu).collect();
        let gpu_ms = mean_of(&gpu);
        let cpu_ms = mean(&|f| f.game.total + f.render_cpu);
        let frame_ms = percentile(&sorted_ms, 0.5);
        let passes = FramePass::ALL
            .iter()
            .enumerate()
            .filter_map(|(index, pass)| {
                let times: Vec<Duration> =
                    self.frames.iter().filter_map(|f| f.passes[index]).collect();
                Some(PassRow {
                    name: pass.label().to_owned(),
                    mean_ms: mean_of(&times)?,
                })
            })
            .collect();
        let mut draws: Vec<u32> = self.frames.iter().map(|f| f.draw_calls).collect();
        draws.sort_unstable();
        let mut triangles: Vec<u64> = self.frames.iter().map(|f| f.triangles).collect();
        triangles.sort_unstable();
        Some(Report {
            format: REPORT_FORMAT,
            name: about.name,
            recorded: about.recorded,
            engine: about.engine,
            project: about.project,
            frames: self.frames(),
            frames_not_kept: self.dropped,
            seconds: self.seconds(),
            average_fps: pacing.average_fps,
            median_fps: 1000.0 / frame_ms.max(1e-6),
            low_1pct_fps: pacing.low_1pct_fps,
            low_01pct_fps: pacing.low_01pct_fps,
            frame_p50_ms: frame_ms,
            frame_p95_ms: percentile(&sorted_ms, 0.95),
            frame_p99_ms: pacing.p99_ms,
            frame_max_ms: percentile(&sorted_ms, 1.0),
            frame_stddev_ms: pacing.stddev_ms,
            cpu_ms,
            scripts_ms: mean(&|f| f.game.scripts),
            physics_ms: mean(&|f| f.game.physics),
            animation_ms: mean(&|f| f.game.animation),
            audio_ms: mean(&|f| f.game.audio),
            drawing_ms: mean(&|f| f.render_cpu),
            gpu_ms,
            passes,
            draw_calls: draws.get(draws.len() / 2).copied().unwrap_or(0),
            triangles: triangles.get(triangles.len() / 2).copied().unwrap_or(0),
            memory_peak_bytes: self.memory_peak.map(|bytes| bytes as u64),
            bound: Bound::of(frame_ms, cpu_ms, gpu_ms).label().to_owned(),
        })
    }
}

fn pass_times(stats: &RenderStats) -> [Option<Duration>; FramePass::COUNT] {
    std::array::from_fn(|index| stats.pass_time(FramePass::ALL[index]))
}

fn mean_of(times: &[Duration]) -> Option<f64> {
    (!times.is_empty())
        .then(|| times.iter().sum::<Duration>().as_secs_f64() * 1000.0 / times.len() as f64)
}

/// The value at `share` (0 to 1) of sorted `values`, nearest rank.
fn percentile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// What a report is of: given by the editor when recording stops.
#[derive(Clone, Debug, Default)]
pub struct About {
    /// The report's name and file name: when it was recorded.
    pub name: String,
    /// When, as RFC 3339.
    pub recorded: String,
    pub engine: String,
    pub project: String,
}

impl About {
    /// Now, for `project`, with this editor's version.
    pub fn now(project: &str) -> About {
        let now = chrono::Local::now();
        About {
            name: now.format("%Y-%m-%d %H-%M-%S").to_string(),
            recorded: now.to_rfc3339(),
            engine: env!("CARGO_PKG_VERSION").to_owned(),
            project: project.to_owned(),
        }
    }
}

/// One GPU pass's mean time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PassRow {
    pub name: String,
    pub mean_ms: f64,
}

/// A recording's numbers, as saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub format: u32,
    pub name: String,
    pub recorded: String,
    pub engine: String,
    pub project: String,
    pub frames: usize,
    /// Frames past [`MAX_FRAMES`], counted but not in the numbers.
    #[serde(default)]
    pub frames_not_kept: usize,
    pub seconds: f64,
    pub average_fps: f64,
    pub median_fps: f64,
    pub low_1pct_fps: f64,
    pub low_01pct_fps: f64,
    pub frame_p50_ms: f64,
    pub frame_p95_ms: f64,
    pub frame_p99_ms: f64,
    pub frame_max_ms: f64,
    pub frame_stddev_ms: f64,
    /// The game frame and the viewport's drawing on the CPU, a frame.
    pub cpu_ms: f64,
    pub scripts_ms: f64,
    pub physics_ms: f64,
    pub animation_ms: f64,
    pub audio_ms: f64,
    pub drawing_ms: f64,
    /// `None` where the GPU can't take timestamps.
    pub gpu_ms: Option<f64>,
    pub passes: Vec<PassRow>,
    pub draw_calls: u32,
    pub triangles: u64,
    pub memory_peak_bytes: Option<u64>,
    /// `Bound::label`: whether the CPU or the GPU set the frame rate.
    pub bound: String,
}

/// Which way a reading is better.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Better {
    Higher,
    Lower,
}

/// One reading of a report, for its tables.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    pub value: f64,
    pub unit: &'static str,
    pub better: Better,
    /// The share past which a worse value is a regression (`None`: never).
    regression: Option<f64>,
}

impl Row {
    pub fn text(&self) -> String {
        format_value(self.value, self.unit)
    }
}

fn format_value(value: f64, unit: &str) -> String {
    match unit {
        "fps" => format!("{value:.1} fps"),
        "ms" => format!("{value:.2} ms"),
        "MB" => format!("{value:.0} MB"),
        "" => thousands(value),
        _ => format!("{value:.2} {unit}"),
    }
}

fn thousands(value: f64) -> String {
    let digits = format!("{:.0}", value.max(0.0));
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// How a reading moved from one report to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Better,
    Same,
    Worse,
    /// Worse past the initiative's regression threshold for that reading:
    /// rerun both to see whether it's more than run-to-run noise.
    Regression,
}

impl Verdict {
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Better => "better",
            Verdict::Same => "about the same",
            Verdict::Worse => "worse",
            Verdict::Regression => "regression",
        }
    }
}

/// One reading's change between two reports.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub name: String,
    pub before: String,
    pub after: String,
    /// The change as a share of before (0.05 is 5% more).
    pub share: Option<f64>,
    pub verdict: Verdict,
}

impl Report {
    /// Every reading, in the order the tables show them.
    pub fn rows(&self) -> Vec<Row> {
        let row = |name: &str, value: f64, unit, better, regression| Row {
            name: name.to_owned(),
            value,
            unit,
            better,
            regression,
        };
        let mut rows = vec![
            row(
                "Frame rate, average",
                self.average_fps,
                "fps",
                Better::Higher,
                None,
            ),
            row(
                "Frame rate, median",
                self.median_fps,
                "fps",
                Better::Higher,
                Some(MEDIAN_REGRESSION),
            ),
            row(
                "1% low",
                self.low_1pct_fps,
                "fps",
                Better::Higher,
                Some(LOW_REGRESSION),
            ),
            row(
                "0.1% low",
                self.low_01pct_fps,
                "fps",
                Better::Higher,
                Some(LOW_REGRESSION),
            ),
            row(
                "Frame time, median",
                self.frame_p50_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row(
                "Frame time, 95th percentile",
                self.frame_p95_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row(
                "Frame time, 99th percentile",
                self.frame_p99_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row(
                "Frame time, longest",
                self.frame_max_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row(
                "Frame time, spread (std dev)",
                self.frame_stddev_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row(
                "CPU, game and drawing",
                self.cpu_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row("CPU, scripts", self.scripts_ms, "ms", Better::Lower, None),
            row("CPU, physics", self.physics_ms, "ms", Better::Lower, None),
            row(
                "CPU, animation",
                self.animation_ms,
                "ms",
                Better::Lower,
                None,
            ),
            row("CPU, audio", self.audio_ms, "ms", Better::Lower, None),
            row("CPU, drawing", self.drawing_ms, "ms", Better::Lower, None),
        ];
        if let Some(gpu) = self.gpu_ms {
            rows.push(row("GPU, frame", gpu, "ms", Better::Lower, None));
        }
        for pass in &self.passes {
            rows.push(row(
                &format!("GPU, {}", pass.name),
                pass.mean_ms,
                "ms",
                Better::Lower,
                None,
            ));
        }
        rows.push(row(
            "Draw calls (median)",
            f64::from(self.draw_calls),
            "",
            Better::Lower,
            None,
        ));
        rows.push(row(
            "Triangles (median)",
            self.triangles as f64,
            "",
            Better::Lower,
            None,
        ));
        if let Some(bytes) = self.memory_peak_bytes {
            rows.push(row(
                "Memory, peak",
                bytes as f64 / 1e6,
                "MB",
                Better::Lower,
                Some(MEMORY_REGRESSION),
            ));
        }
        rows
    }

    /// What changed from `before` to this report, reading by reading; a
    /// reading only one of them has is left out.
    pub fn compare(&self, before: &Report) -> Vec<Change> {
        let old = before.rows();
        self.rows()
            .into_iter()
            .filter_map(|now| {
                let then = old.iter().find(|row| row.name == now.name)?;
                let share = (then.value.abs() > f64::EPSILON)
                    .then(|| (now.value - then.value) / then.value);
                // How much worse, as a share (negative is better).
                let worse = share.map(|share| match now.better {
                    Better::Higher => -share,
                    Better::Lower => share,
                });
                let verdict = match worse {
                    Some(worse) if now.regression.is_some_and(|limit| worse > limit) => {
                        Verdict::Regression
                    }
                    Some(worse) if worse > WORSE => Verdict::Worse,
                    Some(worse) if worse < -WORSE => Verdict::Better,
                    _ => Verdict::Same,
                };
                Some(Change {
                    name: now.name.clone(),
                    before: then.text(),
                    after: now.text(),
                    share,
                    verdict,
                })
            })
            .collect()
    }

    /// The report as Markdown, with its changes from `before` if given.
    pub fn markdown(&self, before: Option<&Report>) -> String {
        let mut out = format!(
            "# Profiler report: {}\n\n- Project: {}\n- Recorded: {}\n- Engine: {}\n- {} frames over {:.1} s ({})\n",
            self.name,
            self.project,
            self.recorded,
            self.engine,
            self.frames,
            self.seconds,
            self.bound
        );
        if self.frames_not_kept > 0 {
            out.push_str(&format!(
                "- The last {} frames were past the recording's limit and are not in these numbers\n",
                self.frames_not_kept
            ));
        }
        if self.gpu_ms.is_none() {
            out.push_str("- No GPU times: this GPU can't take timestamps\n");
        }
        out.push_str("\nEditor Play, measured frame to frame. Numbers compare only on the same machine, project, camera and settings.\n\n");
        match before {
            None => {
                out.push_str("| Reading | Value |\n|---|---|\n");
                for row in self.rows() {
                    out.push_str(&format!("| {} | {} |\n", row.name, row.text()));
                }
            }
            Some(before) => {
                out.push_str(&format!(
                    "Compared with **{}** ({}). A regression is past the thresholds: median frame rate {:.0}% lower, a low {:.0}% lower, memory {:.0}% higher; rerun both before believing one.\n\n| Reading | {} | {} | Change | |\n|---|---|---|---|---|\n",
                    before.name,
                    before.recorded,
                    MEDIAN_REGRESSION * 100.0,
                    LOW_REGRESSION * 100.0,
                    MEMORY_REGRESSION * 100.0,
                    before.name,
                    self.name
                ));
                for change in self.compare(before) {
                    out.push_str(&format!(
                        "| {} | {} | {} | {} | {} |\n",
                        change.name,
                        change.before,
                        change.after,
                        change
                            .share
                            .map(|share| format!("{:+.1}%", share * 100.0))
                            .unwrap_or_else(|| "—".to_owned()),
                        change.verdict.label()
                    ));
                }
            }
        }
        out
    }

    /// Writes `<name>.json` and `<name>.md` into `folder`, made if needed.
    /// A name already saved there (two recordings in the same second) gets
    /// a number: ` (2)`, ` (3)` and so on.
    pub fn save(&mut self, folder: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(folder)?;
        let taken = |name: &str| folder.join(format!("{name}.json")).exists();
        if taken(&self.name) {
            let base = self.name.clone();
            self.name = (2..)
                .map(|number| format!("{base} ({number})"))
                .find(|name| !taken(name))
                .expect("a free name");
        }
        let json = folder.join(format!("{}.json", self.name));
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        fs::write(&json, text)?;
        fs::write(
            folder.join(format!("{}.md", self.name)),
            self.markdown(None),
        )?;
        Ok(json)
    }

    /// Every report saved in `folder`, oldest first; files that aren't
    /// reports (or are of a newer format) are skipped.
    pub fn load_all(folder: &Path) -> Vec<Report> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut reports: Vec<Report> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| serde_json::from_str::<Report>(&fs::read_to_string(path).ok()?).ok())
            .filter(|report| report.format <= REPORT_FORMAT)
            .collect();
        reports.sort_by(|a, b| a.recorded.cmp(&b.recorded));
        reports
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(name: &str) -> About {
        About {
            name: name.to_owned(),
            recorded: format!("2026-11-29T00:00:{name}Z"),
            engine: "test".to_owned(),
            project: "Bench".to_owned(),
        }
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
    fn a_report_has_the_same_frame_rate_numbers_as_bench() {
        // The first frame has no interval, so frames 1 to 10 are the slow ones:
        // 1,000 intervals, 10 of 40 ms and 990 of 10 ms.
        let report = capture(1001, 10, 11, 40).report(about("01")).unwrap();
        let intervals: Vec<Duration> = (0..1000)
            .map(|i| Duration::from_millis(if i < 10 { 40 } else { 10 }))
            .collect();
        let pacing = FramePacing::of(&intervals).unwrap();
        assert!((report.average_fps - pacing.average_fps).abs() < 1e-6);
        assert!(
            (report.low_1pct_fps - 25.0).abs() < 1e-6,
            "{}",
            report.low_1pct_fps
        );
        assert!((report.median_fps - 100.0).abs() < 1e-6);
        assert_eq!(report.frame_max_ms, 40.0);
        assert!((report.physics_ms - 2.0).abs() < 1e-9);
        assert!((report.cpu_ms - 5.0).abs() < 1e-9);
        assert_eq!(report.gpu_ms, Some(3.0));
        assert_eq!(report.passes.len(), 1);
        assert_eq!((report.draw_calls, report.triangles), (100, 50_000));
        assert_eq!(report.memory_peak_bytes, Some(100_001_000));
        assert_eq!(report.frames, 1001);
        assert!((report.seconds - 10.3).abs() < 1e-9);
    }

    #[test]
    fn too_few_frames_make_no_report() {
        assert!(Capture::default().report(about("01")).is_none());
        assert!(capture(1, 10, 0, 0).report(about("01")).is_none());
        assert!(capture(2, 10, 0, 0).report(about("01")).is_some());
    }

    #[test]
    fn a_long_recording_stops_keeping_frames_and_says_so() {
        let mut long = Capture::default();
        for _ in 0..MAX_FRAMES + 5 {
            long.record_game(FrameCost::default(), Some(Duration::from_millis(16)));
        }
        let report = long.report(about("01")).unwrap();
        assert_eq!((report.frames, report.frames_not_kept), (MAX_FRAMES + 5, 5));
        assert!(report.markdown(None).contains("past the recording's limit"));
    }

    #[test]
    fn regressions_follow_the_initiatives_thresholds() {
        let before = capture(600, 10, 0, 0).report(about("01")).unwrap();
        // 2% slower: about the same; 4% slower: a median regression.
        let mut slightly = before.clone();
        slightly.median_fps *= 0.98;
        let mut slower = before.clone();
        slower.median_fps *= 0.96;
        slower.low_1pct_fps *= 0.97;
        slower.memory_peak_bytes = before.memory_peak_bytes.map(|bytes| bytes * 106 / 100);
        slower.physics_ms *= 1.2;
        slower.scripts_ms *= 0.5;
        let verdict = |after: &Report, name: &str| {
            after
                .compare(&before)
                .into_iter()
                .find(|change| change.name == name)
                .unwrap()
                .verdict
        };
        assert_eq!(verdict(&slightly, "Frame rate, median"), Verdict::Same);
        assert_eq!(verdict(&slower, "Frame rate, median"), Verdict::Regression);
        assert_eq!(verdict(&slower, "1% low"), Verdict::Same);
        assert_eq!(verdict(&slower, "Memory, peak"), Verdict::Regression);
        // Readings with no threshold are only worse or better.
        assert_eq!(verdict(&slower, "CPU, physics"), Verdict::Worse);
        assert_eq!(verdict(&slower, "CPU, scripts"), Verdict::Better);
        let markdown = slower.markdown(Some(&before));
        assert!(markdown.contains("| Frame rate, median |"), "{markdown}");
        assert!(markdown.contains("regression"), "{markdown}");
        assert!(markdown.contains("-4.0%"), "{markdown}");
    }

    #[test]
    fn reports_are_saved_and_read_back_oldest_first() {
        let folder = std::env::temp_dir().join(format!("axcenity-profiles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let mut second = capture(10, 10, 0, 0).report(about("02")).unwrap();
        let mut first = capture(10, 20, 0, 0).report(about("01")).unwrap();
        second.save(&folder).unwrap();
        first.save(&folder).unwrap();
        fs::write(folder.join("notes.json"), "{\"not\": \"a report\"}").unwrap();
        let mut newer = first.clone();
        newer.name = "future".to_owned();
        newer.format = REPORT_FORMAT + 1;
        newer.save(&folder).unwrap();
        assert!(folder.join("01.md").exists());
        assert_eq!(Report::load_all(&folder), vec![first.clone(), second]);
        // The same name again is numbered rather than written over.
        let mut again = first.clone();
        again.save(&folder).unwrap();
        assert_eq!(again.name, "01 (2)");
        assert_eq!(Report::load_all(&folder).len(), 3);
        assert!(Report::load_all(&folder.join("missing")).is_empty());
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn counts_read_with_thousands_separators() {
        assert_eq!(thousands(1_234_567.0), "1,234,567");
        assert_eq!(thousands(999.0), "999");
    }
}
