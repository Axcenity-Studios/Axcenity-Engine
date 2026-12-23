//! Performance reports (initiative PI-2 and PI-2b): one format for every
//! measurement the engine makes, whether the editor's Profiler recorded it
//! or a host ran `--bench`. A [`Report`] holds the frame-rate numbers (the
//! same [`FramePacing`] `--bench` prints, plus the median and percentiles),
//! the CPU by step, the GPU by pass, counts and memory, and what they were
//! measured on: the [`Machine`], the [`Gpu`] and its driver, the engine's
//! version and Git commit, the graphics settings, the resolution and the
//! scene. It is saved as JSON (to compare later), CSV (for a spreadsheet)
//! and Markdown (to read or share). [`Report::compare`] grades each reading
//! against an earlier report with the initiative's regression thresholds,
//! and [`Report::differences`] says when two reports weren't measured
//! alike.

mod bench;
pub mod gpu;
pub mod machine;

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axcenity_bench::{Bound, FramePacing};
use serde::{Deserialize, Serialize};

pub use bench::{bench_context, bench_resolution, from_bench, save_bench};
pub use gpu::{Gpu, Limit};
pub use machine::Machine;

/// The report file's format; a newer one isn't read. Format 1 was the
/// editor's first Reports tab, before the machine and settings were kept.
pub const REPORT_FORMAT: u32 = 2;

/// A median frame rate this much lower (as a share) is a regression.
pub const MEDIAN_REGRESSION: f64 = 0.03;
/// A 1% or 0.1% low this much lower is a regression.
pub const LOW_REGRESSION: f64 = 0.05;
/// Memory this much higher is a regression.
pub const MEMORY_REGRESSION: f64 = 0.05;
/// Any other reading this much worse is marked worse (not a regression).
pub const WORSE: f64 = 0.03;

/// What made a report and of what.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// What measured: "editor Play", "player", "testing" or "server".
    pub host: String,
    /// The project's name, or the scene folder's for a `--bench` host.
    pub project: String,
    /// The level, view or scene measured, where the host knows one.
    #[serde(default)]
    pub scene: String,
    /// The engine's version.
    pub engine: String,
    /// The Git commit it was built from (empty if not known).
    #[serde(default)]
    pub commit: String,
    /// "release" or "debug": a debug build's numbers say little.
    #[serde(default)]
    pub build: String,
}

impl Source {
    /// This build, measuring `project`'s `scene` as `host`.
    pub fn current(host: &str, project: &str, scene: &str) -> Source {
        let build = axcenity_release::BuildInfo::current();
        Source {
            host: host.to_owned(),
            project: project.to_owned(),
            scene: scene.to_owned(),
            engine: build.version.to_string(),
            commit: build.commit,
            build: build.profile,
        }
    }

    fn short_commit(&self) -> &str {
        if self.commit.is_empty() {
            "unknown"
        } else {
            &self.commit[..self.commit.len().min(9)]
        }
    }
}

/// How the picture's pixels were made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scaling {
    /// Drawn at the output's size.
    #[default]
    Native,
    /// Drawn at a fixed render scale and scaled up.
    Fixed,
    /// Dynamic resolution moved the render scale while measuring.
    Dynamic,
}

impl Scaling {
    pub fn label(self) -> &'static str {
        match self {
            Scaling::Native => "native",
            Scaling::Fixed => "fixed render scale",
            Scaling::Dynamic => "dynamic resolution",
        }
    }
}

/// The output's size and how it was drawn. Native, scaled and dynamic
/// results are never one number: [`Report::differences`] says so.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Resolution {
    pub width: u32,
    pub height: u32,
    /// The share of the output's width and height drawn (1 is native);
    /// for dynamic resolution, the average.
    pub render_scale: f64,
    pub scaling: Scaling,
}

/// Frame-rate numbers over a run, from each frame's length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pacing {
    pub average_fps: f64,
    pub median_fps: f64,
    pub low_1pct_fps: f64,
    pub low_01pct_fps: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub max_ms: f64,
    pub stddev_ms: f64,
}

impl Pacing {
    /// The numbers of `frames` (each frame's length), or `None` for none.
    /// Average, lows, spread and 99th percentile are [`FramePacing`]'s.
    pub fn of(frames: &[Duration]) -> Option<Pacing> {
        let pacing = FramePacing::of(frames)?;
        let mut sorted: Vec<f64> = frames.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
        sorted.sort_by(f64::total_cmp);
        let p50 = percentile(&sorted, 0.5);
        Some(Pacing {
            average_fps: pacing.average_fps,
            median_fps: 1000.0 / p50.max(1e-6),
            low_1pct_fps: pacing.low_1pct_fps,
            low_01pct_fps: pacing.low_01pct_fps,
            p50_ms: p50,
            p95_ms: percentile(&sorted, 0.95),
            p99_ms: pacing.p99_ms,
            max_ms: percentile(&sorted, 1.0),
            stddev_ms: pacing.stddev_ms,
        })
    }
}

/// The value at `share` (0 to 1) of sorted `values`, nearest rank.
pub fn percentile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (share * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// A step's or a pass's mean time a frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub name: String,
    pub mean_ms: f64,
}

/// Something counted each frame (draw calls, triangles), its median.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Count {
    pub name: String,
    pub median: u64,
}

/// What a report is of, besides its numbers: given by the host.
#[derive(Clone, Debug, Default)]
pub struct Context {
    /// The report's name and file name.
    pub name: String,
    /// When, as RFC 3339.
    pub recorded: String,
    pub source: Source,
    pub machine: Machine,
    pub gpu: Option<Gpu>,
    /// The graphics settings as the host had them (its settings type as
    /// JSON).
    pub graphics: Option<serde_json::Value>,
    pub resolution: Option<Resolution>,
    /// Anything a reader should know, one line each.
    pub notes: Vec<String>,
}

impl Context {
    /// Now, on this machine, named by the local time.
    pub fn now(source: Source) -> Context {
        let now = chrono::Local::now();
        Context {
            name: now.format("%Y-%m-%d %H-%M-%S").to_string(),
            recorded: now.to_rfc3339(),
            source,
            machine: Machine::current(),
            ..Context::default()
        }
    }
}

/// A run's numbers, as the host measured them.
#[derive(Clone, Debug, Default)]
pub struct Measured {
    /// Each kept frame's length (start to next start).
    pub intervals: Vec<Duration>,
    /// Frames counted, kept or not.
    pub frames: usize,
    pub frames_not_kept: usize,
    /// The CPU's work a frame (game and drawing).
    pub cpu_ms: f64,
    pub steps: Vec<Timing>,
    pub gpu_ms: Option<f64>,
    pub passes: Vec<Timing>,
    pub counts: Vec<Count>,
    pub memory_peak_bytes: Option<u64>,
}

/// A run's numbers, with what they were measured on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub format: u32,
    pub name: String,
    pub recorded: String,
    pub source: Source,
    pub machine: Machine,
    #[serde(default)]
    pub gpu: Option<Gpu>,
    #[serde(default)]
    pub graphics: Option<serde_json::Value>,
    #[serde(default)]
    pub resolution: Option<Resolution>,
    pub frames: usize,
    /// Frames counted but not kept (past a recording's limit).
    #[serde(default)]
    pub frames_not_kept: usize,
    pub seconds: f64,
    pub pacing: Pacing,
    pub cpu_ms: f64,
    #[serde(default)]
    pub steps: Vec<Timing>,
    /// `None` where the GPU can't take timestamps (or there is none).
    #[serde(default)]
    pub gpu_ms: Option<f64>,
    #[serde(default)]
    pub passes: Vec<Timing>,
    #[serde(default)]
    pub counts: Vec<Count>,
    #[serde(default)]
    pub memory_peak_bytes: Option<u64>,
    /// `Bound::label`: whether the CPU or the GPU set the frame rate.
    pub bound: String,
    #[serde(default)]
    pub notes: Vec<String>,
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
    pub regression: Option<f64>,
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

/// A whole number with thousands separators: `1,234,567`.
pub fn thousands(value: f64) -> String {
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
    /// The report of `measured`, or `None` with no frame timed.
    pub fn new(context: Context, measured: Measured) -> Option<Report> {
        let pacing = Pacing::of(&measured.intervals)?;
        let seconds = measured.intervals.iter().sum::<Duration>().as_secs_f64();
        let bound = Bound::of(pacing.p50_ms, measured.cpu_ms, measured.gpu_ms);
        Some(Report {
            format: REPORT_FORMAT,
            name: context.name,
            recorded: context.recorded,
            source: context.source,
            machine: context.machine,
            gpu: context.gpu,
            graphics: context.graphics,
            resolution: context.resolution,
            frames: measured.frames.max(measured.intervals.len()),
            frames_not_kept: measured.frames_not_kept,
            seconds,
            pacing,
            cpu_ms: measured.cpu_ms,
            steps: measured.steps,
            gpu_ms: measured.gpu_ms,
            passes: measured.passes,
            counts: measured.counts,
            memory_peak_bytes: measured.memory_peak_bytes,
            bound: bound.label().to_owned(),
            notes: context.notes,
        })
    }

    /// Every reading, in the order the tables show them.
    pub fn rows(&self) -> Vec<Row> {
        let row = |name: String, value: f64, unit, better, regression| Row {
            name,
            value,
            unit,
            better,
            regression,
        };
        let higher = |name: &str, value, regression| {
            row(name.to_owned(), value, "fps", Better::Higher, regression)
        };
        let ms = |name: String, value| row(name, value, "ms", Better::Lower, None);
        let p = &self.pacing;
        let mut rows = vec![
            higher("Frame rate, average", p.average_fps, None),
            higher("Frame rate, median", p.median_fps, Some(MEDIAN_REGRESSION)),
            higher("1% low", p.low_1pct_fps, Some(LOW_REGRESSION)),
            higher("0.1% low", p.low_01pct_fps, Some(LOW_REGRESSION)),
            ms("Frame time, median".into(), p.p50_ms),
            ms("Frame time, 95th percentile".into(), p.p95_ms),
            ms("Frame time, 99th percentile".into(), p.p99_ms),
            ms("Frame time, longest".into(), p.max_ms),
            ms("Frame time, spread (std dev)".into(), p.stddev_ms),
            ms("CPU, frame work".into(), self.cpu_ms),
        ];
        for step in &self.steps {
            rows.push(ms(format!("CPU, {}", step.name), step.mean_ms));
        }
        if let Some(gpu) = self.gpu_ms {
            rows.push(ms("GPU, frame".into(), gpu));
        }
        for pass in &self.passes {
            rows.push(ms(format!("GPU, {}", pass.name), pass.mean_ms));
        }
        for count in &self.counts {
            rows.push(row(
                format!("{} (median)", count.name),
                count.median as f64,
                "",
                Better::Lower,
                None,
            ));
        }
        if let Some(bytes) = self.memory_peak_bytes {
            rows.push(row(
                "Memory".into(),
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

    /// The readings past a regression threshold against `before`.
    pub fn regressions(&self, before: &Report) -> Vec<Change> {
        self.compare(before)
            .into_iter()
            .filter(|change| change.verdict == Verdict::Regression)
            .collect()
    }

    /// How `before` was measured differently, one line each: another
    /// machine, card, driver, build, host, scene, size, scaling or
    /// settings. Empty when they compare like for like.
    pub fn differences(&self, before: &Report) -> Vec<String> {
        let mut out = Vec::new();
        let mut differ = |what: &str, then: String, now: String| {
            if then != now {
                out.push(format!("{what}: {then} → {now}"));
            }
        };
        differ("Host", before.source.host.clone(), self.source.host.clone());
        differ(
            "Project",
            before.source.project.clone(),
            self.source.project.clone(),
        );
        differ(
            "Scene",
            before.source.scene.clone(),
            self.source.scene.clone(),
        );
        differ(
            "Build",
            before.source.build.clone(),
            self.source.build.clone(),
        );
        let cpu = |report: &Report| report.machine.cpu.clone().unwrap_or_default();
        differ("CPU", cpu(before), cpu(self));
        let gpu = |report: &Report| {
            report
                .gpu
                .as_ref()
                .map(|gpu| format!("{} ({})", gpu.name, gpu.backend))
                .unwrap_or_default()
        };
        differ("GPU", gpu(before), gpu(self));
        let driver = |report: &Report| {
            report
                .gpu
                .as_ref()
                .map(|gpu| format!("{} {}", gpu.driver, gpu.driver_info))
                .unwrap_or_default()
        };
        differ("Driver", driver(before), driver(self));
        let size = |report: &Report| {
            report
                .resolution
                .map(|r| format!("{} × {}", r.width, r.height))
                .unwrap_or_default()
        };
        differ("Size", size(before), size(self));
        let scaling = |report: &Report| {
            report
                .resolution
                .map(|r| format!("{} at {:.0}%", r.scaling.label(), r.render_scale * 100.0))
                .unwrap_or_default()
        };
        differ("Scaling", scaling(before), scaling(self));
        if before.graphics != self.graphics {
            out.push("Graphics settings differ".to_owned());
        }
        out
    }

    /// The report as Markdown, with its changes from `before` if given.
    pub fn markdown(&self, before: Option<&Report>) -> String {
        let mut out = format!("# Performance report: {}\n\n", self.name);
        let s = &self.source;
        let _ = writeln!(
            out,
            "- Measured by: {}{}",
            s.host,
            if s.scene.is_empty() {
                format!(", {}", s.project)
            } else {
                format!(", {} ({})", s.project, s.scene)
            }
        );
        let _ = writeln!(out, "- Recorded: {}", self.recorded);
        let _ = writeln!(
            out,
            "- Engine: {} ({} build, commit {})",
            s.engine,
            if s.build.is_empty() {
                "unknown"
            } else {
                &s.build
            },
            s.short_commit()
        );
        let _ = writeln!(
            out,
            "- {} frames over {} ({})",
            self.frames,
            seconds(self.seconds),
            self.bound
        );
        if s.build == "debug" {
            out.push_str("- **A debug build**: its numbers say little about a release build's\n");
        }
        if let Some(r) = self.resolution {
            let _ = writeln!(
                out,
                "- Drawn at {} × {}, {} ({:.0}% render scale)",
                r.width,
                r.height,
                r.scaling.label(),
                r.render_scale * 100.0
            );
        }
        if self.frames_not_kept > 0 {
            let _ = writeln!(
                out,
                "- The last {} frames were past the recording's limit and are not in these numbers",
                self.frames_not_kept
            );
        }
        if self.gpu_ms.is_none() {
            out.push_str("- No GPU times: this host or GPU can't take timestamps\n");
        }
        for note in &self.notes {
            let _ = writeln!(out, "- {note}");
        }
        out.push_str("\n## Machine\n\n");
        out.push_str(&self.machine.markdown());
        if let Some(gpu) = &self.gpu {
            out.push_str(&gpu.markdown());
        }
        out.push_str(
            "\nNumbers compare only on the same machine, project, camera and settings.\n\n",
        );
        match before {
            None => {
                out.push_str("## Readings\n\n| Reading | Value |\n|---|---|\n");
                for row in self.rows() {
                    let _ = writeln!(out, "| {} | {} |", row.name, row.text());
                }
            }
            Some(before) => {
                let _ = write!(
                    out,
                    "## Compared with {} ({})\n\nA regression is past the thresholds: median frame rate {:.0}% lower, a low {:.0}% lower, memory {:.0}% higher; rerun both before believing one.\n\n",
                    before.name,
                    before.recorded,
                    MEDIAN_REGRESSION * 100.0,
                    LOW_REGRESSION * 100.0,
                    MEMORY_REGRESSION * 100.0,
                );
                let differences = self.differences(before);
                if !differences.is_empty() {
                    out.push_str("**Not measured alike**, so changes may not be the engine's:\n\n");
                    for difference in differences {
                        let _ = writeln!(out, "- {difference}");
                    }
                    out.push('\n');
                }
                let _ = writeln!(
                    out,
                    "| Reading | {} | {} | Change | |\n|---|---|---|---|---|",
                    before.name, self.name
                );
                for change in self.compare(before) {
                    let _ = writeln!(
                        out,
                        "| {} | {} | {} | {} | {} |",
                        change.name,
                        change.before,
                        change.after,
                        change
                            .share
                            .map(|share| format!("{:+.1}%", share * 100.0))
                            .unwrap_or_else(|| "—".to_owned()),
                        change.verdict.label()
                    );
                }
            }
        }
        if let Some(graphics) = &self.graphics {
            let _ = write!(
                out,
                "\n## Graphics settings\n\n```json\n{}\n```\n",
                serde_json::to_string_pretty(graphics).unwrap_or_default()
            );
        }
        out
    }

    /// The readings as CSV: `reading,value,unit`.
    pub fn csv(&self) -> String {
        let mut out = String::from("reading,value,unit\n");
        for row in self.rows() {
            let _ = writeln!(out, "{},{},{}", csv_field(&row.name), row.value, row.unit);
        }
        out
    }

    /// The changes from `before` as CSV:
    /// `reading,before,after,change_percent,verdict`.
    pub fn compare_csv(&self, before: &Report) -> String {
        let old = before.rows();
        let mut out = String::from("reading,before,after,unit,change_percent,verdict\n");
        let now = self.rows();
        for change in self.compare(before) {
            let value = |rows: &[Row]| {
                rows.iter()
                    .find(|row| row.name == change.name)
                    .map(|row| (row.value, row.unit))
            };
            let (Some((then, unit)), Some((after, _))) = (value(&old), value(&now)) else {
                continue;
            };
            let _ = writeln!(
                out,
                "{},{then},{after},{unit},{},{}",
                csv_field(&change.name),
                change
                    .share
                    .map(|share| format!("{:.2}", share * 100.0))
                    .unwrap_or_default(),
                change.verdict.label()
            );
        }
        out
    }

    /// Writes `<name>.json`, `<name>.csv` and `<name>.md` into `folder`,
    /// made if needed. A name already saved there (two reports in the same
    /// second) gets a number: ` (2)`, ` (3)` and so on. Each file is
    /// written beside its place and then moved in, so a crash never leaves
    /// half a report.
    pub fn save(&mut self, folder: &Path) -> io::Result<PathBuf> {
        fs::create_dir_all(folder)?;
        let taken = |name: &str| folder.join(format!("{name}.json")).fs_exists();
        if taken(&self.name) {
            let base = self.name.clone();
            self.name = (2..)
                .map(|number| format!("{base} ({number})"))
                .find(|name| !taken(name))
                .expect("a free name");
        }
        let json = folder.join(format!("{}.json", self.name));
        write_whole(
            &folder.join(format!("{}.md", self.name)),
            &self.markdown(None),
        )?;
        write_whole(&folder.join(format!("{}.csv", self.name)), &self.csv())?;
        // The JSON last: a report is listed once its JSON is there.
        let text = serde_json::to_string_pretty(self).map_err(io::Error::other)?;
        write_whole(&json, &text)?;
        Ok(json)
    }

    /// A report read from a JSON file.
    pub fn load(path: &Path) -> io::Result<Report> {
        let text = fs::read_to_string(path)?;
        let report: Report = serde_json::from_str(&text).map_err(|err| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("not a performance report of format {REPORT_FORMAT}: {err}"),
            )
        })?;
        if report.format > REPORT_FORMAT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "written by a newer engine (report format {}; this one reads {REPORT_FORMAT})",
                    report.format
                ),
            ));
        }
        Ok(report)
    }

    /// Every report saved in `folder`, oldest first; files that aren't
    /// reports (or are of another format) are skipped.
    pub fn load_all(folder: &Path) -> Vec<Report> {
        let Ok(entries) = fs::read_dir(folder) else {
            return Vec::new();
        };
        let mut reports: Vec<Report> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
            .filter_map(|path| Report::load(&path).ok())
            .collect();
        reports.sort_by(|a, b| a.recorded.cmp(&b.recorded));
        reports
    }
}

/// A length of time for a reader: `12.3 s`, or `0.48 s` when short.
pub fn seconds(seconds: f64) -> String {
    if seconds < 10.0 {
        format!("{seconds:.2} s")
    } else {
        format!("{seconds:.1} s")
    }
}

/// A CSV field, quoted if it has a comma or a quote.
fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// Writes `text` to a file beside `path`, then renames it over `path`.
fn write_whole(path: &Path, text: &str) -> io::Result<()> {
    let mut partial = path.as_os_str().to_owned();
    partial.push(".partial");
    let partial = PathBuf::from(partial);
    fs::write(&partial, text)?;
    fs::rename(&partial, path)
}

#[cfg(test)]
mod tests;
