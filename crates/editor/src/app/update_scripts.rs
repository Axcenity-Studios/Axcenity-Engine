//! Update Scripts (Edit menu; ADR-0055, `docs/research/naming.md`): every
//! script's old names, such as `workspace` and `Instance.new("Frame")`,
//! changed to the names Axcenity uses now (`project::plan_script_update_of`).
//! Scripts are read as the editor has them, like Find in Scripts: a tab's
//! unsaved code, a block script's unsaved blocks. It asks first, listing
//! what changes, and is one undo step, like Replace All.

use std::collections::BTreeSet;
use std::fs;
use std::sync::Arc;

use axcenity_project::{self as project, ScriptUpdatePlan};

use super::find_in_scripts::Source;
use super::*;
use crate::history::BlobChange;

impl EditorApp {
    /// Plans Update Scripts and asks before making it, or says there's
    /// nothing to update. Not during Play.
    pub(super) fn ask_update_scripts(&mut self) {
        if self.playing() {
            self.output.error("Press Stop to update scripts.");
            return;
        }
        if self.project.is_none() {
            return;
        }
        let files: Vec<(String, String)> = self
            .script_sources()
            .into_iter()
            .filter_map(|(path, source)| match source {
                Source::Code(text) => Some((path, text)),
                Source::Blocks(script) => serde_json::to_string_pretty(&script)
                    .ok()
                    .map(|text| (path, text)),
            })
            .collect();
        let plan = project::plan_script_update_of(files);
        for problem in &plan.problems {
            self.output.warning(problem.clone());
        }
        if plan.updates.is_empty() {
            self.output
                .info("Update Scripts: every script already uses the names now.");
            self.toasts
                .success("Every script already uses the names now");
            return;
        }
        self.update_scripts_prompt = Some(plan);
    }

    /// "Update scripts to the names now?", while it's waiting.
    pub(super) fn update_scripts_prompt(&mut self, ctx: &egui::Context) {
        let Some(plan) = &self.update_scripts_prompt else {
            return;
        };
        let files = plan.updates.len();
        let update = format!(
            "Update {files} {}",
            if files == 1 { "Script" } else { "Scripts" }
        );
        let outcome = dialog::ask(
            ctx,
            &dialog::Question {
                id: "update scripts",
                icon: icons::ARROWS_CLOCKWISE,
                tone: dialog::Tone::Question,
                title: "Update scripts to the names now?",
                message: &prompt_message(plan),
                items: prompt_items(plan),
            },
            &[
                dialog::Button::new(icons::X, "Cancel", dialog::Kind::Plain),
                dialog::Button::new(icons::ARROWS_CLOCKWISE, &update, dialog::Kind::Main),
            ],
        );
        match outcome {
            Some(dialog::Outcome::Picked(1)) => {
                let plan = self.update_scripts_prompt.take().expect("checked above");
                self.update_scripts(&plan);
            }
            Some(_) => self.update_scripts_prompt = None,
            None => {}
        }
    }

    /// Writes every script `plan` changes, as one undo step.
    fn update_scripts(&mut self, plan: &ScriptUpdatePlan) {
        if self.playing() {
            self.output.error("Press Stop to update scripts.");
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let blobs: Vec<BlobChange> = plan
            .updates
            .iter()
            .map(|update| BlobChange {
                path: update.path.clone(),
                before: fs::read(folder.join(&update.path)).ok().map(Arc::new),
                after: Some(Arc::new(update.after.clone().into_bytes())),
            })
            .collect();
        let written = self.write_package_files(&blobs);
        let names: usize = plan
            .updates
            .iter()
            .take(written)
            .map(|update| update.changes.len())
            .sum();
        let blobs: Vec<BlobChange> = blobs.into_iter().take(written).collect();
        let message = format!(
            "Updated {names} old {} in {written} {}.",
            if names == 1 { "name" } else { "names" },
            if written == 1 { "script" } else { "scripts" }
        );
        self.output.info(format!("Update Scripts: {message}"));
        self.toasts.success(message);
        self.history
            .record_blobs(&mut self.world, "Update Scripts".to_owned(), blobs);
        if self.find.results.is_ok() && !self.find.query.is_empty() {
            self.search_scripts();
        }
    }
}

fn prompt_message(plan: &ScriptUpdatePlan) -> String {
    let names = plan.change_count();
    format!(
        "{names} old {} in {} {} will change to the names Axcenity uses now. The old names \
         still work, so this only tidies your scripts. A name changes only where the code \
         shows what it means; comments and your own text stay as they are. Undo puts \
         everything back.",
        if names == 1 { "name" } else { "names" },
        plan.updates.len(),
        if plan.updates.len() == 1 {
            "script"
        } else {
            "scripts"
        },
    )
}

/// A line for each script that changes (its renames, each once), then one
/// for each old name kept.
fn prompt_items(plan: &ScriptUpdatePlan) -> Vec<(&'static str, String)> {
    let mut items: Vec<(&'static str, String)> = plan
        .updates
        .iter()
        .map(|update| {
            let renames: BTreeSet<String> = update
                .changes
                .iter()
                .map(|change| format!("{} → {}", change.old, change.new))
                .collect();
            let icon = if project::is_block_script(&update.path) {
                icons::PUZZLE_PIECE
            } else {
                icons::FILE_CODE
            };
            (
                icon,
                format!(
                    "{}: {}",
                    update.path,
                    renames.into_iter().collect::<Vec<_>>().join(", ")
                ),
            )
        })
        .collect();
    items.extend(plan.kept.iter().map(|(path, name)| {
        (
            icons::INFO,
            format!("Keeps `{name}` in {path}, which has a variable of its own by that name."),
        )
    }));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::tests::copy_of_example;

    const LUA: &str = "scripts/Watch.server.lua";

    #[test]
    fn update_scripts_asks_then_updates_tabs_and_files_as_one_undo_step() {
        let folder = copy_of_example("touched-blocks", "update-scripts");
        let old = "local ball = workspace.BlueBall\nball.CFrame = CFrame.new()\n";
        let new = "local ball = world.BlueBall\nball.Transform = Transform.new()\n";
        fs::write(folder.join(LUA), old).unwrap();
        let mut app = EditorApp::new(Some(&folder));
        app.open_script(LUA, None);

        app.ask_update_scripts();
        let plan = app.update_scripts_prompt.as_ref().expect("asks first");
        assert_eq!(plan.updates.len(), 1, "{:?}", plan.updates);
        assert_eq!(
            prompt_items(plan)[0].1,
            format!("{LUA}: CFrame → Transform, workspace → world")
        );
        assert_eq!(
            fs::read_to_string(folder.join(LUA)).unwrap(),
            old,
            "nothing changes before Update"
        );

        let plan = app.update_scripts_prompt.take().unwrap();
        app.update_scripts(&plan);
        assert_eq!(fs::read_to_string(folder.join(LUA)).unwrap(), new);
        assert_eq!(app.tabs.get(LUA).unwrap().text, new);

        app.undo();
        assert_eq!(fs::read_to_string(folder.join(LUA)).unwrap(), old);
        assert_eq!(app.tabs.get(LUA).unwrap().text, old);
        app.redo();
        assert_eq!(fs::read_to_string(folder.join(LUA)).unwrap(), new);

        // With nothing left to update, it says so and doesn't ask.
        app.ask_update_scripts();
        assert!(app.update_scripts_prompt.is_none());
        let _ = fs::remove_dir_all(&folder);
    }
}
