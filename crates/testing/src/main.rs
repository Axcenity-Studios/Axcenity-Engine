//! `axcenity-test`: runs a project's game tests without a window and exits
//! with 1 when any fail, for CI. `--junit <file>` also writes the results
//! as JUnit XML.
//!
//! Benchmarks (roadmap I1, `docs/development/benchmarks.md`):
//! `--make-s10k <folder>` writes the S10k measurement scene there,
//! `--make-crowd <folder>` the crowd scene (unified Phase 93),
//! `--make-streaming <folder>` the 4 × 4 km streaming world (Phase 80),
//! `--make-stress <folder> --workload <parts|lights|bodies|particles|characters|grass|terrain|rocks|textured|houses|causeways>
//! --level <low|mainstream|high>` a stress scene (performance PI-8),
//! `--make-showcase <folder> --from <Overgrown Carriage> [--view <view>]`
//! the showcase scene made from the owner's project, and
//! `--bench <frames>` runs a project's start level headless, as a test
//! does, and prints each frame step's times instead of running tests;
//! `--bench-report <folder>` also saves them as a performance report.

use std::path::PathBuf;
use std::process::ExitCode;

use axcenity_core::bench::BenchRun;
use axcenity_testing::{RunEvent, Runner, Selection, junit};

const USAGE: &str = "usage: axcenity-test <project-folder> [--junit <results.xml>] [--bench <frames> [--bench-report <folder>]]\n\
                     \x20      axcenity-test --make-s10k <folder>\n\
                     \x20      axcenity-test --make-crowd <folder>\n\
                     \x20      axcenity-test --make-streaming <folder>\n\
                     \x20      axcenity-test --make-stress <folder> --workload <parts|lights|bodies|particles|characters|grass|terrain|rocks|textured|houses|causeways> --level <low|mainstream|high>\n\
                     \x20      axcenity-test --make-showcase <folder> --from <project> [--view interior|exterior|pond|tour]\n\
                     example: cargo run -p axcenity-testing -- crates/samples/projects/character";

fn main() -> ExitCode {
    let mut project = None;
    let mut junit_path = None;
    let mut bench = None;
    let mut bench_report = None;
    // `args_os` instead of `args` so folder names that aren't valid Unicode still work.
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--junit" {
            match args.next() {
                Some(path) => junit_path = Some(PathBuf::from(path)),
                None => return usage("--junit needs a file to write"),
            }
        } else if arg == "--bench" {
            match args
                .next()
                .and_then(|frames| frames.to_str()?.parse::<usize>().ok())
                .filter(|&frames| frames > 0)
            {
                Some(frames) => bench = Some(frames),
                None => return usage("--bench needs how many frames to measure, such as 600"),
            }
        } else if arg == "--bench-report" {
            match args.next() {
                Some(folder) => bench_report = Some(PathBuf::from(folder)),
                None => return usage("--bench-report needs the folder to save the report in"),
            }
        } else if arg == "--make-s10k" {
            let Some(folder) = args.next() else {
                return usage("--make-s10k needs a folder to write the scene in");
            };
            let folder = PathBuf::from(folder);
            if let Err(err) = axcenity_testing::s10k::write(&folder) {
                eprintln!("error: could not write `{}`: {err}", folder.display());
                return ExitCode::from(2);
            }
            println!(
                "{} written to `{}`",
                axcenity_testing::s10k::summary(),
                folder.display()
            );
            return ExitCode::SUCCESS;
        } else if arg == "--make-crowd" {
            let Some(folder) = args.next() else {
                return usage("--make-crowd needs a folder to write the scene in");
            };
            let folder = PathBuf::from(folder);
            if let Err(err) = axcenity_testing::crowd::write(&folder) {
                eprintln!("error: could not write `{}`: {err}", folder.display());
                return ExitCode::from(2);
            }
            println!(
                "{} written to `{}`",
                axcenity_testing::crowd::summary(),
                folder.display()
            );
            return ExitCode::SUCCESS;
        } else if arg == "--make-streaming" {
            let Some(folder) = args.next() else {
                return usage("--make-streaming needs a folder to write the scene in");
            };
            let folder = PathBuf::from(folder);
            if let Err(err) = axcenity_testing::streaming_world::write(&folder) {
                eprintln!("error: could not write `{}`: {err}", folder.display());
                return ExitCode::from(2);
            }
            println!(
                "{} written to `{}`",
                axcenity_testing::streaming_world::summary(),
                folder.display()
            );
            return ExitCode::SUCCESS;
        } else if arg == "--make-stress" {
            let Some(folder) = args.next() else {
                return usage("--make-stress needs a folder to write the scene in");
            };
            let (mut workload, mut level) = (None, None);
            while let Some(option) = args.next() {
                let value = args.next();
                let value = value.as_ref().and_then(|value| value.to_str());
                match (option.to_str(), value) {
                    (Some("--workload"), Some(value)) => {
                        workload = axcenity_testing::stress::Workload::from_name(value);
                    }
                    (Some("--level"), Some(value)) => {
                        level = axcenity_testing::stress::Level::from_name(value);
                    }
                    _ => {
                        return usage(
                            "--make-stress takes --workload <workload> and --level <level>",
                        );
                    }
                }
            }
            let (Some(workload), Some(level)) = (workload, level) else {
                return usage(
                    "--make-stress needs --workload parts, lights, bodies, particles, characters, grass, terrain or rocks \
                     and --level low, mainstream or high",
                );
            };
            let folder = PathBuf::from(folder);
            if let Err(err) = axcenity_testing::stress::write(&folder, workload, level) {
                eprintln!("error: could not write `{}`: {err}", folder.display());
                return ExitCode::from(2);
            }
            println!(
                "{} written to `{}`",
                axcenity_testing::stress::summary(workload, level),
                folder.display()
            );
            return ExitCode::SUCCESS;
        } else if arg == "--make-showcase" {
            let Some(folder) = args.next() else {
                return usage("--make-showcase needs a folder to write the scene in");
            };
            let (mut from, mut view) = (None, String::from("interior"));
            while let Some(option) = args.next() {
                let value = args.next();
                match (option.to_str(), value) {
                    (Some("--from"), Some(value)) => from = Some(PathBuf::from(value)),
                    (Some("--view"), Some(value)) => view = value.to_string_lossy().into_owned(),
                    _ => return usage("--make-showcase takes --from <project> and --view <view>"),
                }
            }
            let Some(from) = from else {
                return usage("--make-showcase needs --from <the Overgrown Carriage project>");
            };
            let folder = PathBuf::from(folder);
            if let Err(err) = axcenity_testing::showcase::write(&folder, &from, &view) {
                eprintln!("error: could not write `{}`: {err}", folder.display());
                return ExitCode::from(2);
            }
            println!(
                "{} written to `{}`",
                axcenity_testing::showcase::summary(&view),
                folder.display()
            );
            return ExitCode::SUCCESS;
        } else if arg == "--help" || arg == "-h" {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        } else if project.is_none() {
            project = Some(PathBuf::from(arg));
        } else {
            return usage("give one project folder");
        }
    }
    let Some(project) = project else {
        return usage("give a project folder");
    };

    let mut runner = match Runner::open(&project) {
        Ok(runner) => runner,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::from(2);
        }
    };
    if bench_report.is_some() && bench.is_none() {
        return usage("--bench-report goes with --bench");
    }
    if let Some(frames) = bench {
        return match runner.bench(BenchRun::DEFAULT_WARM_UP, frames) {
            Ok((run, problems)) => {
                for problem in problems {
                    eprintln!("{problem}");
                }
                let scene = axcenity_core::bench::scene_name(&project);
                print!("{}", run.finish_text("testing", &scene));
                if let Some(folder) = &bench_report {
                    let context = axcenity_perf_report::bench_context("testing", &scene);
                    match axcenity_perf_report::save_bench(&run, folder, context) {
                        Ok(path) => println!("report saved as {}", path.display()),
                        Err(err) => {
                            eprintln!("error: couldn't save the report: {err}");
                            return ExitCode::from(2);
                        }
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::from(2)
            }
        };
    }
    let files = runner.spec_files();
    println!(
        "Testing \"{}\": {} spec file{}",
        runner.name(),
        files.len(),
        if files.len() == 1 { "" } else { "s" }
    );
    let results = runner.run(&Selection::All, &mut |event| {
        if let RunEvent::Finished(result) = event {
            match &result.failure {
                None => println!("PASS {} > {}", result.file, result.title()),
                Some(failure) => {
                    println!("FAIL {} > {}", result.file, result.title());
                    for line in failure.message.lines() {
                        println!("     {line}");
                    }
                    for line in &result.output {
                        println!("     | {line}");
                    }
                }
            }
        }
    });
    let failed = results.iter().filter(|result| !result.passed()).count();
    println!("{} passed, {failed} failed", results.len() - failed);
    if let Some(path) = junit_path
        && let Err(err) = std::fs::write(&path, junit::junit_xml(runner.name(), &results))
    {
        eprintln!("error: could not write `{}`: {err}", path.display());
        return ExitCode::from(2);
    }
    if failed > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("error: {problem}\n\n{USAGE}");
    ExitCode::from(2)
}
