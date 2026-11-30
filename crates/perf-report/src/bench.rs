//! A report of a `--bench` run: the same numbers `BenchRun::finish_text`
//! prints, in the report format the editor's Profiler saves, so a
//! command-line run and an editor recording compare with one tool.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use axcenity_core::bench::BenchRun;

use crate::{Context, Count, Measured, Report, Resolution, Scaling, Source, Timing};

/// The context of a `--bench` run of `scene` by `host`, now. Memory is read
/// once, at the end ([`save_bench`]), and the report says so.
pub fn bench_context(host: &str, scene: &str) -> Context {
    let mut context = Context::now(Source::current(host, scene, ""));
    context.name = format!("{} {host} {scene}", context.name);
    context
}

/// The resolution a run was drawn at: `size` from `BenchRun::size`, at
/// `render_scale` (1 is native), or at an average of `render_scale` while
/// `dynamic` resolution moved it.
pub fn bench_resolution(
    size: Option<(u32, u32)>,
    render_scale: f32,
    dynamic: bool,
) -> Option<Resolution> {
    let (width, height) = size?;
    let render_scale = f64::from(render_scale);
    Some(Resolution {
        width,
        height,
        render_scale,
        scaling: if dynamic {
            Scaling::Dynamic
        } else if (render_scale - 1.0).abs() < 1e-6 {
            Scaling::Native
        } else {
            Scaling::Fixed
        },
    })
}

/// Writes `run`'s report into `folder` (JSON, CSV and Markdown) and
/// returns the JSON's path. The process's memory is read now.
pub fn save_bench(run: &BenchRun, folder: &Path, mut context: Context) -> io::Result<PathBuf> {
    let memory = memory_stats::memory_stats().map(|usage| usage.physical_mem as u64);
    if memory.is_some() {
        context
            .notes
            .push("Memory is the process's, read once at the end of the run".to_owned());
    }
    let mut report = from_bench(run, context, memory)
        .ok_or_else(|| io::Error::other("the run kept no frames to report"))?;
    report.save(folder)
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The report of `run`, or `None` if it kept no frame. `memory_peak` is the
/// process's largest memory while measuring, where the host read it.
pub fn from_bench(
    run: &BenchRun,
    mut context: Context,
    memory_peak: Option<u64>,
) -> Option<Report> {
    let steps: Vec<_> = run.samples.summaries();
    let waited: f64 = steps
        .iter()
        .filter(|step| run.is_wait(step.name))
        .map(|step| millis(step.mean))
        .sum();
    let gpu_timed = run.gpu.frames() > 0;
    for (name, time) in run.startup() {
        context
            .notes
            .push(format!("{name}: {:.1} ms", millis(time)));
    }
    let measured = Measured {
        intervals: run.frame_lengths(),
        frames: run.samples.frames(),
        frames_not_kept: 0,
        cpu_ms: millis(run.samples.frame_summary().mean) - waited,
        steps: steps
            .iter()
            .filter(|step| !run.is_wait(step.name))
            .map(|step| Timing {
                name: step.name.to_owned(),
                mean_ms: millis(step.mean),
            })
            .collect(),
        gpu_ms: gpu_timed.then(|| millis(run.gpu.frame_summary().mean)),
        passes: if gpu_timed {
            run.gpu
                .summaries()
                .iter()
                .map(|pass| Timing {
                    name: pass.name.to_owned(),
                    mean_ms: millis(pass.mean),
                })
                .collect()
        } else {
            Vec::new()
        },
        counts: run
            .counts()
            .into_iter()
            .map(|(name, median)| Count {
                name: name.to_owned(),
                median,
            })
            .collect(),
        memory_peak_bytes: memory_peak,
    };
    let mut report = Report::new(context, measured)?;
    // The bound as `--bench` prints it, from the run's own medians.
    report.bound = run.bound().label().to_owned();
    Some(report)
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use axcenity_core::bench::Laps;

    use super::*;
    use crate::Source;

    #[test]
    fn a_bench_run_reports_its_steps_gpu_and_counts() {
        let mut run = BenchRun::new(2, 20);
        let mut started = Instant::now();
        while {
            let laps = Laps::timed(
                started,
                &[
                    ("Physics", Duration::from_millis(3)),
                    ("Scripts", Duration::from_millis(1)),
                ],
            );
            run.record_gpu(
                Duration::from_millis(5),
                &[("Shadows", Duration::from_millis(2))],
            );
            run.record_counts(&[("draw calls", 100)]);
            started += Duration::from_millis(4);
            !run.record(&laps)
        } {}
        let context = Context::now(Source::current("testing", "S10k", ""));
        let report = from_bench(&run, context, Some(1 << 30)).unwrap();
        assert_eq!(report.frames, 20);
        assert!((report.pacing.median_fps - 250.0).abs() < 1e-6);
        assert!((report.cpu_ms - 4.0).abs() < 1e-9);
        assert_eq!(report.steps.len(), 2);
        assert_eq!(report.gpu_ms, Some(5.0));
        assert_eq!(report.passes[0].name, "Shadows");
        assert_eq!(report.counts[0].median, 100);
        assert_eq!(report.memory_peak_bytes, Some(1 << 30));
        assert_eq!(report.bound, run.bound().label());
        assert_eq!(report.source.host, "testing");
    }
}
