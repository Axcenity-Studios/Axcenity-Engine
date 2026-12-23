//! A project made from the Ground template (for its game menu kit) and from
//! the Arena sample (the multiplayer acceptance game, a genre template until
//! 2026-12-23) loads without problems and passes its own game tests
//! (`tests/*.spec.lua`), through `Runner` (which the editor's Tests panel
//! uses too) and the `axcenity-test` binary, so they keep working as the
//! engine changes.

use std::path::PathBuf;

use axcenity_project::Template;
use axcenity_testing::{Runner, Selection};

/// What a project is made from: a New Project template or a sample.
#[derive(Clone, Copy)]
enum Source {
    Template(Template),
    Sample(&'static str),
}

impl Source {
    fn name(self) -> &'static str {
        match self {
            Source::Template(template) => template.command_name(),
            Source::Sample(name) => name,
        }
    }
}

/// A new project made from `source` in a fresh temporary folder.
fn new_project(source: Source) -> PathBuf {
    let parent = std::env::temp_dir().join(format!(
        "axcenity-template-tests-{}-{}",
        source.name(),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&parent);
    std::fs::create_dir_all(&parent).unwrap();
    match source {
        Source::Template(template) => {
            axcenity_project::create_project_from(&parent, "My Game", template).unwrap()
        }
        Source::Sample(name) => axcenity_project::create_project_from_sample(
            &parent,
            "My Game",
            &axcenity_samples::project(name),
        )
        .unwrap(),
    }
}

/// Runs every test of a project made from `source`, and fails with each
/// failure, its output, and the game's output.
fn passes_its_game_tests(source: Source) {
    let folder = new_project(source);
    let name = source.name();
    let project = axcenity_project::load(&folder).unwrap();
    assert!(
        project.problems.is_empty(),
        "{name}: {:#?}",
        project.problems
    );
    let mut runner = Runner::open(&folder).unwrap();
    let results = runner.run(&Selection::All, &mut |_| {});
    let failures: Vec<String> = results
        .iter()
        .filter(|result| !result.passed())
        .map(|result| {
            format!(
                "{} > {}: {}\n    {}",
                result.file,
                result.title(),
                result.failure.as_ref().unwrap().message,
                result.output.join("\n    ")
            )
        })
        .collect();
    assert!(
        failures.is_empty(),
        "{name}: {} of {} failed:\n{}",
        failures.len(),
        results.len(),
        failures.join("\n")
    );
    // The menu tests, and a sample's own.
    let files: std::collections::BTreeSet<_> = results.iter().map(|r| r.file.as_str()).collect();
    let wanted = if matches!(source, Source::Sample(_)) {
        2
    } else {
        1
    };
    assert!(files.len() >= wanted, "{name}: only {files:?}");
    let errors: Vec<_> = results
        .iter()
        .flat_map(|result| &result.output)
        .filter(|line| line.starts_with("error:") || line.starts_with("warning:"))
        .collect();
    assert!(errors.is_empty(), "{name}: {errors:#?}");

    // `axcenity-test`, as CI runs it, finds and passes the same tests.
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_axcenity-test"))
        .arg(&folder)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "{stdout}");
    let counts = format!("{} passed, 0 failed", results.len());
    assert!(stdout.contains(&counts), "{name}: {stdout}");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
}

#[test]
fn the_arena_sample_passes_its_game_tests() {
    passes_its_game_tests(Source::Sample("arena"));
}

/// Ground has the game menu kit, with its game test.
#[test]
fn the_baseplate_template_passes_its_game_tests() {
    passes_its_game_tests(Source::Template(Template::Ground));
}
