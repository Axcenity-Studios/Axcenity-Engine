//! Move into Folders… and Put Back… for texture maps, from the Assets
//! panel and Ctrl+K (`project::plan_organize`, `project::plan_put_back`).
//! Both say first what moves where, and move nothing until it's confirmed.
//! Each is one undo step that keeps every file it moved or rewrote, the
//! saved world file included, and the world's properties.

use std::sync::Arc;

use super::asset_refs::merge_steps;
use super::*;
use crate::history::{BlobChange, PropertyEdit};
use axcenity_project as project;

/// What the texture map prompt is asking about.
pub(super) enum MapsPrompt {
    Organize(project::OrganizePlan),
    PutBack(Vec<project::PutBack>),
}

impl EditorApp {
    /// Move into Folders… in the Assets panel (and Ctrl+K): works out
    /// which materials' loose maps can move into a folder of their own, and
    /// asks, listing what goes where. Not during Play.
    pub(in crate::app) fn organize_texture_packs(&mut self) {
        if self.playing() {
            self.output.error("Press Stop to move assets.");
            return;
        }
        let Some((folder, level)) = self.project_scope() else {
            return;
        };
        let images = crate::asset_browser::loose_images(&crate::asset_browser::scan(&folder));
        let plan = project::plan_organize(&folder, &self.world, level.as_deref(), &images);
        if plan.packs.is_empty() && plan.kept.is_empty() {
            self.output
                .info("No loose texture maps to move: each material's maps are together.");
            return;
        }
        self.maps_prompt = Some(MapsPrompt::Organize(plan));
    }

    /// Put Back… in the Assets panel (and Ctrl+K): finds the maps an
    /// earlier Organize moved while something still looks for them in their
    /// old place, and asks before moving them back.
    pub(in crate::app) fn put_back_texture_maps(&mut self) {
        if self.playing() {
            self.output.error("Press Stop to move assets.");
            return;
        }
        let Some((folder, _)) = self.project_scope() else {
            return;
        };
        let found = project::plan_put_back(&folder, &self.world);
        if found.is_empty() {
            self.output
                .info("No moved texture maps to put back: everything finds its maps.");
            return;
        }
        self.maps_prompt = Some(MapsPrompt::PutBack(found));
    }

    /// The open project's folder and open level.
    fn project_scope(&self) -> Option<(PathBuf, Option<String>)> {
        self.project
            .as_ref()
            .map(|project| (project.folder.clone(), project.level.clone()))
    }

    /// Tells the Assets panel how many maps Put Back… would move, when the
    /// project's files have changed since it last looked. Only a project
    /// with texture sets named after their folders (as Organize makes them)
    /// is read for it.
    pub(super) fn check_put_back(&mut self) {
        let generation = self.asset_browser.generation();
        if self.put_back_checked == Some(generation) {
            return;
        }
        self.put_back_checked = Some(generation);
        let organized = self.asset_browser.listed().any(|entry| {
            let Some((folder, name)) = entry.path.rsplit_once('/') else {
                return false;
            };
            name.strip_suffix(axcenity_assets::TEXTURE_SET_SUFFIX)
                .is_some_and(|stem| folder.rsplit('/').next() == Some(stem))
        });
        let count = match (&self.project, organized) {
            (Some(project), true) => project::plan_put_back(&project.folder, &self.world)
                .iter()
                .map(|put_back| put_back.moves.len())
                .sum(),
            _ => 0,
        };
        self.asset_browser.set_put_back(count);
    }

    /// The prompt for Move into Folders… or Put Back…, while one is up.
    pub(super) fn maps_prompt(&mut self, ctx: &egui::Context) {
        let Some(prompt) = &self.maps_prompt else {
            return;
        };
        let (question, buttons) = match prompt {
            MapsPrompt::Organize(plan) => organize_question(plan),
            MapsPrompt::PutBack(found) => put_back_question(found),
        };
        let buttons: Vec<dialog::Button> = buttons
            .iter()
            .map(|(icon, label, main)| {
                let kind = if *main {
                    dialog::Kind::Main
                } else {
                    dialog::Kind::Plain
                };
                dialog::Button::new(icon, label, kind)
            })
            .collect();
        let confirm = buttons.len() - 1;
        let outcome = dialog::ask(
            ctx,
            &dialog::Question {
                id: "texture maps",
                icon: icons::FOLDER_SIMPLE,
                tone: dialog::Tone::Question,
                title: &question.title,
                message: &question.message,
                items: question.items,
            },
            &buttons,
        );
        match outcome {
            Some(dialog::Outcome::Picked(picked)) if picked == confirm && confirm > 0 => {
                match self.maps_prompt.take().expect("checked above") {
                    MapsPrompt::Organize(plan) => self.organize(&plan),
                    MapsPrompt::PutBack(found) => self.put_back(&found),
                }
            }
            Some(_) => self.maps_prompt = None,
            None => {}
        }
    }

    /// Moves each pack of `plan` into its folder with a texture set,
    /// pointing everything that uses a map at its new place (the saved
    /// world file too), as one undo step. A map whose move can't be planned
    /// now (the project changed since the prompt) stays, and its material
    /// gets no set unless another of its maps moved.
    pub(super) fn organize(&mut self, plan: &project::OrganizePlan) {
        if self.playing() {
            self.output.error("Press Stop to move assets.");
            return;
        }
        let Some((folder, level)) = self.project_scope() else {
            return;
        };
        let mut blobs: Vec<BlobChange> = Vec::new();
        let mut properties: Vec<PropertyEdit> = Vec::new();
        let mut sets = 0;
        let mut moved_files = 0;
        for pack in &plan.packs {
            let moved = self.move_files(
                &folder,
                level.as_deref(),
                &pack.moves,
                &mut blobs,
                &mut properties,
            );
            if moved.is_empty() {
                continue;
            }
            moved_files += moved.len();
            let (path, set) =
                axcenity_assets::pack_texture_set(&folder, &pack.folder, &pack.name, &moved);
            let before = std::fs::read(folder.join(&path)).ok().map(Arc::new);
            let text = axcenity_assets::texture_set_json(&set).into_bytes();
            let set_blob = BlobChange {
                path: path.clone(),
                before,
                after: Some(Arc::new(text)),
            };
            if self.write_package_files(std::slice::from_ref(&set_blob)) == 1 {
                blobs.push(set_blob);
                sets += 1;
            }
        }
        self.record_maps_step("Move Texture Maps into Folders", blobs, properties);
        let message = format!(
            "Moved {moved_files} texture {} into {sets} {} with a texture set each. Undo moves them back.",
            if moved_files == 1 { "map" } else { "maps" },
            if sets == 1 { "folder" } else { "folders" }
        );
        self.output.info(message.clone());
        self.toasts.success(message);
    }

    /// Moves each map of `found` back to where it was, pointing anything
    /// that names its folder place at the old one, and removes each set
    /// nothing uses, as one undo step.
    pub(super) fn put_back(&mut self, found: &[project::PutBack]) {
        if self.playing() {
            self.output.error("Press Stop to move assets.");
            return;
        }
        let Some((folder, level)) = self.project_scope() else {
            return;
        };
        let mut blobs: Vec<BlobChange> = Vec::new();
        let mut properties: Vec<PropertyEdit> = Vec::new();
        let mut moved_files = 0;
        for put_back in found {
            let moved = self.move_files(
                &folder,
                level.as_deref(),
                &put_back.moves,
                &mut blobs,
                &mut properties,
            );
            moved_files += moved.len();
            if moved.len() != put_back.moves.len() {
                continue;
            }
            let unused =
                project::find_references(&folder, &self.world, level.as_deref(), &put_back.set)
                    .is_empty();
            if let (true, Ok(before)) = (unused, std::fs::read(folder.join(&put_back.set))) {
                let remove = BlobChange {
                    path: put_back.set.clone(),
                    before: Some(Arc::new(before)),
                    after: None,
                };
                if self.write_package_files(std::slice::from_ref(&remove)) == 1 {
                    blobs.push(remove);
                }
            }
        }
        self.record_maps_step("Put Back Texture Maps", blobs, properties);
        let message = format!(
            "Put {moved_files} texture {} back where the project looks for {}. Undo moves {} again.",
            if moved_files == 1 { "map" } else { "maps" },
            if moved_files == 1 { "it" } else { "them" },
            if moved_files == 1 { "it" } else { "them" },
        );
        self.output.info(message.clone());
        self.toasts.success(message);
    }

    /// Makes each move of `moves` as Rename plans it, adding its changes to
    /// `blobs` and `properties`. Returns where the files that moved are now.
    fn move_files(
        &mut self,
        folder: &Path,
        level: Option<&str>,
        moves: &[(String, String)],
        blobs: &mut Vec<BlobChange>,
        properties: &mut Vec<PropertyEdit>,
    ) -> Vec<String> {
        let mut moved = Vec::new();
        for (from, to) in moves {
            let file = from.rsplit('/').next().unwrap_or(from);
            match project::plan_rename(folder, &self.world, level, from, to) {
                Ok(step) => {
                    let (written, edits) = self.make_move_plan(step);
                    // Stopped part way (a file couldn't be written): the
                    // old file is still there, as new copies go first.
                    if written.iter().any(|blob| blob.path == *to) {
                        moved.push(to.clone());
                    }
                    blobs.extend(written);
                    properties.extend(edits);
                }
                Err(err) => self
                    .output
                    .warning(format!("Left `{file}` where it is: {err}.")),
            }
        }
        moved
    }

    /// Records the moves' changes as the one undo step `label`.
    fn record_maps_step(
        &mut self,
        label: &str,
        blobs: Vec<BlobChange>,
        properties: Vec<PropertyEdit>,
    ) {
        let (blobs, properties) = merge_steps(blobs, properties);
        self.history.record_blobs_and_properties(
            &mut self.world,
            label.to_owned(),
            blobs,
            properties,
        );
        self.asset_browser.refresh();
        self.put_back_checked = None;
    }
}

/// A prompt's words.
struct Words {
    title: String,
    message: String,
    items: Vec<(&'static str, String)>,
}

/// A prompt's buttons: icon, label, and whether it's the one that acts.
/// The one that acts is last.
type Buttons = Vec<(&'static str, String, bool)>;

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// The file names of `moves`' files, shortened past a few.
fn names(moves: &[(String, String)], pick: impl Fn(&(String, String)) -> &str) -> String {
    let mut names: Vec<&str> = moves
        .iter()
        .map(|pair| {
            let path = pick(pair);
            path.rsplit('/').next().unwrap_or(path)
        })
        .collect();
    if names.len() > 4 {
        let more = names.len() - 3;
        names.truncate(3);
        return format!("{} and {more} more", names.join(", "));
    }
    names.join(", ")
}

fn organize_question(plan: &project::OrganizePlan) -> (Words, Buttons) {
    let files = plan.file_count();
    let mut items: Vec<(&'static str, String)> = plan
        .packs
        .iter()
        .map(|pack| {
            (
                icons::FOLDER_SIMPLE,
                format!(
                    "{} → {}/",
                    names(&pack.moves, |(from, _)| from),
                    pack.folder
                ),
            )
        })
        .collect();
    items.extend(plan.kept.iter().map(|kept| {
        (
            icons::INFO,
            format!("Stays where it is: {} ({}).", kept.name, kept.reason),
        )
    }));
    let stays = if plan.kept.is_empty() {
        String::new()
    } else {
        format!(
            " {} where {} {}, because something names {} in a way that can't be changed to match.",
            plural(plan.kept.len(), "material stays", "materials stay"),
            if plan.kept.len() == 1 { "it" } else { "they" },
            if plan.kept.len() == 1 { "is" } else { "are" },
            if plan.kept.len() == 1 {
                "its maps"
            } else {
                "their maps"
            },
        )
    };
    if plan.packs.is_empty() {
        let words = Words {
            title: "These texture maps can't be moved".to_owned(),
            message: format!("Nothing moves.{stays}"),
            items,
        };
        return (words, vec![(icons::CHECK, "OK".to_owned(), true)]);
    }
    let words = Words {
        title: "Move texture maps into folders?".to_owned(),
        message: format!(
            "This moves {} on disk into {}, one for each material, so each material shows as \
             one tile here. Everything that uses them (the world and its saved file, \
             materials, prefabs, levels, scripts) is changed to the new places, and each \
             keeps its asset ID. Undo (Ctrl+Z) moves them all back.{stays}",
            plural(files, "texture file", "texture files"),
            plural(plan.packs.len(), "new folder", "new folders"),
        ),
        items,
    };
    let buttons = vec![
        (icons::X, "Cancel".to_owned(), false),
        (
            icons::FOLDER_SIMPLE,
            format!("Move {}", plural(files, "File", "Files")),
            true,
        ),
    ];
    (words, buttons)
}

fn put_back_question(found: &[project::PutBack]) -> (Words, Buttons) {
    let files: usize = found.iter().map(|put_back| put_back.moves.len()).sum();
    let items = found
        .iter()
        .map(|put_back| {
            let back_to = put_back.moves[0]
                .1
                .rsplit_once('/')
                .map_or("", |(folder, _)| folder);
            (
                icons::ARROW_U_UP_LEFT,
                format!(
                    "{} → back to {back_to}/",
                    names(&put_back.moves, |(from, _)| from)
                ),
            )
        })
        .collect();
    let words = Words {
        title: "Put moved texture maps back?".to_owned(),
        message: format!(
            "{} moved into folders, but the project still looks for {} in the old place, so {} \
             missing. This moves each file back to where it was, with its asset ID, and \
             removes the folder's texture set if nothing uses it. Undo (Ctrl+Z) moves {} \
             again.",
            plural(files, "texture file was", "texture files were"),
            if files == 1 { "it" } else { "them" },
            if files == 1 {
                "it shows as"
            } else {
                "they show as"
            },
            if files == 1 { "it" } else { "them" },
        ),
        items,
    };
    let buttons = vec![
        (icons::X, "Cancel".to_owned(), false),
        (
            icons::ARROW_U_UP_LEFT,
            format!("Put Back {}", plural(files, "File", "Files")),
            true,
        ),
    ];
    (words, buttons)
}

/// `axcenity-editor --put-back-texture-maps <project folder> [--apply]`:
/// lists the maps Put Back… would move in a project that isn't open in the
/// editor, and with `--apply` moves them (`project::put_back_on_disk`).
/// Close the project in the editor first.
pub(crate) const PUT_BACK_FLAG: &str = "--put-back-texture-maps";

pub(crate) fn put_back_from_command_line(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> bool {
    let Some(project) = args.next().map(PathBuf::from) else {
        eprintln!("usage: axcenity-editor {PUT_BACK_FLAG} <project folder> [--apply]");
        return false;
    };
    let apply = args.any(|arg| arg == "--apply");
    if !project.join(project::MANIFEST_FILE).is_file() {
        eprintln!(
            "{PUT_BACK_FLAG}: `{}` is not a project folder",
            project.display()
        );
        return false;
    }
    let found = project::plan_put_back(&project, &World::new());
    for put_back in &found {
        println!("{}:", put_back.set);
        for (from, to) in &put_back.moves {
            println!("  {from} -> {to}");
        }
    }
    let files: usize = found.iter().map(|put_back| put_back.moves.len()).sum();
    if !apply {
        println!(
            "{files} texture maps would go back. Run again with --apply to move them (close \
             the project in the editor first)."
        );
        return true;
    }
    match project::put_back_on_disk(&project) {
        Ok(done) => {
            let moved: usize = done.iter().map(|put_back| put_back.moves.len()).sum();
            println!("Put back {moved} texture maps.");
            true
        }
        Err(err) => {
            eprintln!("{PUT_BACK_FLAG}: {err}");
            false
        }
    }
}
