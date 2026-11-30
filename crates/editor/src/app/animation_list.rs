//! The Animation tab's Clips & Animations list: deleting and duplicating
//! an Animation with its clip, each one undo step (renaming goes through
//! the clip's Rename, `record_asset_files`).

use axcenity_core::{ClassName, InstanceId, Value};

use super::EditorApp;
use crate::animation::store;
use crate::history::{self, Move, Place, TextChange};

impl EditorApp {
    /// Takes the Animation `id` out of the world and deletes its clip's
    /// file, unless another Animation or a state machine plays that clip
    /// (then the file stays and Output says why), as one undo step.
    pub(in crate::app) fn delete_animation(&mut self, id: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let Some(instance) = self
            .world
            .get(id)
            .filter(|i| i.class() == ClassName::Animation)
        else {
            return;
        };
        let name = instance.name().to_owned();
        let clip = instance
            .property("Clip")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let Some(place) = history::place_of(&self.world, id) else {
            return;
        };
        let mut texts = Vec::new();
        let mut kept = Vec::new();
        if !clip.is_empty() && folder.join(&clip).is_file() {
            let others = self.animations_playing(&clip, id);
            let machines = store::controllers_using(&folder, &clip);
            kept = others.into_iter().chain(machines).collect();
            if kept.is_empty() {
                match store::delete_asset(&folder, &clip) {
                    Ok(files) => texts.extend(files.into_iter().map(|file| TextChange {
                        path: file.path,
                        before: file.before,
                        after: file.after,
                    })),
                    Err(err) => {
                        self.output
                            .error(format!("Could not delete `{clip}`: {err}"));
                        return;
                    }
                }
            }
        }
        if let Err(err) = history::put(&mut self.world, id, None) {
            self.output.error(format!("Could not delete {name}: {err}"));
            return;
        }
        let moves = vec![Move {
            id,
            before: Some(place),
            after: None,
        }];
        self.history
            .record_files_and_tree(&mut self.world, format!("Delete {name}"), texts, moves);
        if self.selected == Some(id) {
            self.selected = None;
        }
        self.selection.retain(|selected| *selected != id);
        self.asset_browser.refresh();
        self.animation.refresh();
        if kept.is_empty() {
            self.output
                .info(format!("Deleted {name} and its clip. Undo puts them back."));
        } else {
            self.output.info(format!(
                "Deleted {name}. Its clip `{clip}` is kept: {} still play it.",
                kept.join(", ")
            ));
        }
    }

    /// Copies the Animation `id`'s clip to a new file and puts an
    /// Animation playing the copy right after it, as one undo step.
    pub(in crate::app) fn duplicate_animation(&mut self, id: InstanceId) {
        if self.playing() {
            return;
        }
        let Some(folder) = self.project.as_ref().map(|project| project.folder.clone()) else {
            return;
        };
        let Some(instance) = self
            .world
            .get(id)
            .filter(|i| i.class() == ClassName::Animation)
        else {
            return;
        };
        let name = instance.name().to_owned();
        let Some(clip) = instance
            .property("Clip")
            .and_then(Value::as_str)
            .filter(|clip| !clip.is_empty())
            .map(str::to_owned)
        else {
            return;
        };
        let Some(place) = history::place_of(&self.world, id) else {
            return;
        };
        let written = match store::duplicate_clip(&folder, &clip) {
            Ok(written) => written,
            Err(err) => {
                self.output
                    .error(format!("Could not copy the clip `{clip}`: {err}"));
                return;
            }
        };
        let copy = self.world.duplicate(id);
        let copy = match copy {
            Ok(copy) => copy,
            Err(err) => {
                let _ = store::apply_file_diffs(&folder, &undo(&written.files));
                self.output
                    .error(format!("Could not duplicate {name}: {err}"));
                return;
            }
        };
        let copy_name = axcenity_anim::files::clip_name(&written.path).to_owned();
        let _ = self.world.set_name(copy, copy_name.clone());
        let _ = self
            .world
            .set_property(copy, "Clip", Value::String(written.path.clone()));
        let after = Place {
            parent: place.parent,
            index: place.index + 1,
        };
        if let Err(err) = history::put(&mut self.world, copy, Some(after)) {
            let _ = store::apply_file_diffs(&folder, &undo(&written.files));
            self.output
                .error(format!("Could not duplicate {name}: {err}"));
            return;
        }
        let texts = written
            .files
            .into_iter()
            .map(|file| TextChange {
                path: file.path,
                before: file.before,
                after: file.after,
            })
            .collect();
        self.history.record_files_and_tree(
            &mut self.world,
            format!("Duplicate {name}"),
            texts,
            vec![Move {
                id: copy,
                before: None,
                after: Some(after),
            }],
        );
        self.asset_browser.refresh();
        self.animation.refresh();
        self.output.info(format!(
            "Duplicated {name} as {copy_name}, playing `{}`.",
            written.path
        ));
    }

    /// The full names of the Animations other than `except` that play
    /// `clip`.
    fn animations_playing(&self, clip: &str, except: InstanceId) -> Vec<String> {
        self.world
            .descendants(self.world.root())
            .into_iter()
            .filter(|&id| id != except)
            .filter(|&id| {
                self.world.get(id).is_some_and(|i| {
                    i.class() == ClassName::Animation
                        && i.property("Clip").and_then(Value::as_str) == Some(clip)
                })
            })
            .map(|id| self.world.full_name(id).unwrap_or_default())
            .collect()
    }
}

/// `files` the other way round, to take back a change written to disk.
fn undo(files: &[store::FileDiff]) -> Vec<store::FileDiff> {
    files
        .iter()
        .map(|file| store::FileDiff {
            path: file.path.clone(),
            before: file.after.clone(),
            after: file.before.clone(),
        })
        .collect()
}
