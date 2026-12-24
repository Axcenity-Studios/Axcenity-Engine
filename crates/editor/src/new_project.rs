//! `axcenity-editor --new-project <where> [--template <name>] [--name
//! <name>]`: makes a project as File > New Project does, without a window,
//! and prints its folder (production readiness P0.3: scripted checks of
//! the whole workflow start from a fresh project, as a person's does).
//!
//! `<name>` is a built-in template's command-line name (`ground`, `empty`),
//! the name of one of the engine's sample projects (`arena`: the genre
//! templates were removed on 2026-12-23, and the Arena is a sample now, so
//! `--template arena` makes the same game as before), or a `.axtemplate`
//! file someone made.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use axcenity_project::Template;

/// The command-line flag that makes a project and exits.
pub const FLAG: &str = "--new-project";

/// The name a project gets when `--name` doesn't give one, as New Project's.
const DEFAULT_NAME: &str = "New Project";

/// What the command was asked to make.
#[derive(Debug, PartialEq)]
struct Asked {
    parent: PathBuf,
    template: Source,
    name: String,
}

#[derive(Debug, PartialEq)]
enum Source {
    BuiltIn(Template),
    /// A sample project's folder.
    Sample(PathBuf),
    File(PathBuf),
}

fn usage() -> String {
    let names: Vec<&str> = Template::ALL.iter().map(|t| t.command_name()).collect();
    format!(
        "usage: axcenity-editor {FLAG} <where> [--template <name>|<file.axtemplate>] [--name <project name>]\n\
         templates: {} (ground if none is given), a sample's name (arena) or a template file",
        names.join(", ")
    )
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Result<Asked, String> {
    let Some(parent) = args.next() else {
        return Err(usage());
    };
    let mut asked = Asked {
        parent: PathBuf::from(parent),
        template: Source::BuiltIn(Template::Ground),
        name: DEFAULT_NAME.to_owned(),
    };
    while let Some(flag) = args.next() {
        let Some(value) = args.next() else {
            return Err(usage());
        };
        let value = value.to_string_lossy().into_owned();
        match flag.to_str() {
            Some("--template") => {
                let is_file = Path::new(&value).extension().and_then(|e| e.to_str())
                    == Some(axcenity_project::TEMPLATE_EXTENSION);
                asked.template = if let Some(template) = Template::from_command_name(&value) {
                    Source::BuiltIn(template)
                } else if let Some(sample) = crate::start::find_sample(&value) {
                    Source::Sample(sample)
                } else if is_file {
                    Source::File(PathBuf::from(value))
                } else {
                    return Err(format!("there's no template called {value}\n{}", usage()));
                }
            }
            Some("--name") if !value.trim().is_empty() => asked.name = value,
            _ => return Err(usage()),
        }
    }
    Ok(asked)
}

/// Makes the project `asked` names; its folder, or why it couldn't.
fn make(asked: &Asked) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&asked.parent)
        .map_err(|err| format!("could not make {}: {err}", asked.parent.display()))?;
    match &asked.template {
        Source::BuiltIn(template) => {
            axcenity_project::create_project_from(&asked.parent, &asked.name, *template)
                .map_err(|err| format!("{err}: {}", err.source))
        }
        Source::Sample(sample) => {
            axcenity_project::create_project_from_sample(&asked.parent, &asked.name, sample)
                .map_err(|err| format!("{err}: {}", err.source))
        }
        Source::File(file) => {
            axcenity_project::create_project_from_template_file(&asked.parent, &asked.name, file)
                .map_err(|err| format!("{:#}", anyhow::Error::new(err)))
        }
    }
}

/// Runs the command; true when the project was made.
pub fn run_from_command_line(args: impl Iterator<Item = OsString>) -> bool {
    let made = parse(args).and_then(|asked| make(&asked));
    match made {
        Ok(folder) => {
            println!("{}", folder.display());
            true
        }
        Err(why) => {
            eprintln!("{why}");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn it_takes_a_template_and_a_name_in_any_order() {
        let asked = parse(args(&["games", "--name", "Duel", "--template", "arena"])).unwrap();
        assert_eq!(asked.parent, PathBuf::from("games"));
        assert_eq!(
            asked.template,
            Source::Sample(crate::start::find_sample("arena").unwrap())
        );
        assert_eq!(asked.name, "Duel");
        let plain = parse(args(&["games"])).unwrap();
        assert_eq!(plain.template, Source::BuiltIn(Template::Ground));
        assert_eq!(plain.name, DEFAULT_NAME);
        let file = parse(args(&["games", "--template", "mine.axtemplate"])).unwrap();
        assert_eq!(
            file.template,
            Source::File(PathBuf::from("mine.axtemplate"))
        );
        assert!(parse(args(&[])).is_err());
        assert!(parse(args(&["games", "--template"])).is_err());
        let err = parse(args(&["games", "--template", "racing"])).unwrap_err();
        assert!(err.contains("no template called racing"), "{err}");
        assert!(err.contains("ground, empty"), "{err}");
    }

    #[test]
    fn it_makes_the_project_new_project_makes_and_it_loads() {
        let parent = std::env::temp_dir().join(format!(
            "axcenity-editor-new-project-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&parent);
        let asked = parse(args(&[
            parent.to_str().unwrap(),
            "--template",
            "arena",
            "--name",
            "Duel",
        ]))
        .unwrap();
        let folder = make(&asked).unwrap();
        assert_eq!(folder, parent.join("Duel"));
        let project = axcenity_project::load(&folder).unwrap();
        assert!(project.problems.is_empty(), "{:?}", project.problems);
        assert_eq!(project.manifest.name, "Duel");
        assert!(folder.join("scripts/Arena.server.lua").is_file());
        // With the players' character the sample leaves out.
        assert!(
            folder
                .join(axcenity_project::DEFAULT_CHARACTER_PREFAB_PATH)
                .is_file()
        );
        // A second one of the same name is refused, as New Project does.
        assert!(make(&asked).is_err());
        let _ = std::fs::remove_dir_all(&parent);
    }
}
