//! Prints the Advisor's look findings for a project, without the editor:
//! `cargo run --release -p axcenity-editor-advisor --example look_report --
//! <project folder>...`. It changes no project file: a project saved by
//! an older engine (which loading would upgrade in place) is skipped. Like
//! the editor, loading a model writes its cooked copy and simpler levels
//! into the project's `.axcenity/imported` cache when they aren't there.

use std::path::Path;

use axcenity_assets::{Assets, LodReport, LookReport};
use axcenity_core::{ClassName, Value};
use axcenity_editor_advisor::{Basis, Inputs, advise};

fn main() {
    for folder in std::env::args().skip(1) {
        report(Path::new(&folder));
    }
}

fn report(folder: &Path) {
    println!("# {}\n", folder.display());
    match axcenity_project::read_manifest(folder) {
        Some(manifest) if manifest.format_version == axcenity_project::FORMAT_VERSION => {}
        Some(manifest) => {
            println!(
                "Skipped: saved in format {} (this engine reads {}); opening it would upgrade it.\n",
                manifest.format_version,
                axcenity_project::FORMAT_VERSION
            );
            return;
        }
        None => {
            println!("Skipped: no project manifest.\n");
            return;
        }
    }
    let project = match axcenity_project::load(folder) {
        Ok(project) => project,
        Err(err) => {
            println!("Skipped: {err}\n");
            return;
        }
    };
    let world = &project.world;
    let assets = Assets::new(folder);
    // Load every model the world places, as the editor will have by the
    // time Analyze is pressed.
    for id in world.all_below(world.workspace(), |class| class == ClassName::MeshPart) {
        if let Some(mesh) = world
            .get(id)
            .and_then(|part| part.property("MeshId"))
            .and_then(Value::as_str)
        {
            assets.model_blocking(mesh);
        }
    }
    let sky = world
        .get(world.lighting())
        .and_then(|lighting| lighting.property("SkyImage"))
        .and_then(Value::as_str)
        .and_then(|path| assets.sky_image_blocking(path));
    let models = |mesh: &str| {
        assets
            .model_blocking(mesh)
            .map(|model| LodReport::of(&model))
    };
    let looks = |mesh: &str| {
        assets
            .model_blocking(mesh)
            .map(|model| LookReport::of(&model))
    };
    let sky_image = |_: &str| sky.clone();
    let (findings, _) = advise(&Inputs {
        world,
        frame: None,
        models: &models,
        scripts: None,
        still: None,
        looks: &looks,
        sky_image: &sky_image,
    });
    let looks: Vec<_> = findings
        .iter()
        .filter(|finding| finding.basis == Basis::Look)
        .collect();
    if looks.is_empty() {
        println!("Nothing found.\n");
    }
    for finding in looks {
        println!("## {} ({})\n", finding.title, finding.severity.label());
        for line in &finding.evidence {
            println!("- {line}");
        }
        if let Some(fix) = &finding.fix {
            println!("- Fix offered: {}", fix.label);
            for change in &fix.changes {
                println!(
                    "  - {}: {:?} -> {:?}",
                    change.property, change.before, change.after
                );
            }
        }
        println!();
    }
}
