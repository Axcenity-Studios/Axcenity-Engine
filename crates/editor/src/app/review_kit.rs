//! Build ▸ Measure ▸ Review Panel (engineering toolkit M9): the review kit
//! in any project, so a built or hosted game can be walked through with
//! its review pins and design options. It writes the kit's files (the
//! `Review` prefab, `review.css`, its client and server scripts, and the
//! LocalGui module; `axcenity_project::add_review_kit`, which keeps any
//! the project has) and places a linked copy of the prefab in the
//! Workspace as one undo step, as Interface ▸ Game Menu does.

use axcenity_locale::tr;

use super::*;

impl EditorApp {
    /// Adds the review kit to the open project and places its panel, or
    /// selects the panel when the Workspace has one.
    pub(super) fn insert_review_kit(&mut self) {
        let Some(project) = &self.project else {
            self.output.info(tr(
                "Save the world as a project first: the review panel is files in it.",
            ));
            return;
        };
        let folder = project.folder.clone();
        let workspace = self.world.workspace();
        if let Some(panel) = self.world.find_first_child(workspace, "Review") {
            self.select_from_viewport(Some(panel));
            self.output.info(tr(
                "The World has a Review panel already. Open it in the UI Designer to change it, \
                 or its colours in review.css.",
            ));
            return;
        }
        let written = match axcenity_project::add_review_kit(&folder) {
            Ok(written) => written,
            Err(err) => {
                self.output.error(format!(
                    "Could not add the review panel's files: {}",
                    files::chain(&err)
                ));
                return;
            }
        };
        for &path in &written {
            let Ok(source) = std::fs::read_to_string(folder.join(path)) else {
                continue;
            };
            if path.starts_with("scripts/") {
                self.add_script(path, source);
            } else if path.ends_with(".css") {
                if let Some(project) = &mut self.project {
                    project
                        .stylesheet_texts
                        .insert(path.to_owned(), source.clone());
                }
                self.refresh_stylesheet(path, &source);
            }
        }
        let ids = match self.instantiate_prefab(axcenity_project::REVIEW_PREFAB, workspace) {
            Ok(ids) if !ids.is_empty() => ids,
            Ok(_) => {
                self.output
                    .error("The review panel's prefab has nothing in it.");
                return;
            }
            Err(err) => {
                self.output
                    .error(format!("Could not place the review panel: {err}"));
                return;
            }
        };
        // Taken out again, so placing it is one undo step that puts it back.
        for &id in &ids {
            let _ = self.world.set_parent(id, None);
        }
        self.place_new(workspace, ids, tr("Insert Review Panel").to_string());
        self.output.info(tr(
            "Inserted the review panel: in Play or a built game, Review at the top right lists \
             the pins (click one to go to it) and switches the design options. Host the game \
             for a group review.",
        ));
    }
}

#[cfg(test)]
#[path = "review_kit_tests.rs"]
mod tests;
