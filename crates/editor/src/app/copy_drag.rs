//! Ctrl+drag copies (shared building-tool rule 7, as SketchUp's Move):
//! a move let go with Ctrl held leaves what was dragged where it was and
//! puts a copy where it went, as one undo step ("Copy Pad"). Typing `x5`
//! straight after makes an array of it, as after Duplicate and a move
//! (`copy_array.rs`). Shift is the move's free key, as in every tool.

use std::collections::HashMap;

use axcenity_core::InstanceId;

use super::*;
use crate::history::{self, Move, Place, PropertyEdit};
use crate::viewport::DragKind;

/// What [`EditorApp::make_copies`] made, last original first.
pub(super) struct Copies {
    pub copies: Vec<InstanceId>,
    /// Each copy going into the tree, for its undo step.
    pub moves: Vec<Move>,
    /// The originals' names.
    pub names: Vec<String>,
    /// Each original with its copy.
    pub pairs: Vec<(InstanceId, InstanceId)>,
}

impl EditorApp {
    /// Copies each of `ids` (ones that can't be edited are left out, with
    /// `verb` in the note why) and puts each copy right after its original,
    /// named like it. Nothing is recorded: the caller makes the undo step.
    pub(super) fn make_copies(&mut self, ids: Vec<InstanceId>, verb: &str) -> Copies {
        let mut made = Copies {
            copies: Vec::new(),
            moves: Vec::new(),
            names: Vec::new(),
            pairs: Vec::new(),
        };
        // Backwards, so each original's place is still right when its copy goes in.
        for id in ids.into_iter().rev() {
            let Some(name) = self.editable_name(id, verb) else {
                continue;
            };
            let Some(original) = history::place_of(&self.world, id) else {
                continue;
            };
            let copy = self.world.duplicate(id).expect("checked it can be edited");
            let copy_name = tree::unique_name(&self.world, original.parent, &name);
            self.world.set_name(copy, copy_name).expect("just made");
            let after = Place {
                parent: original.parent,
                index: original.index + 1,
            };
            if let Err(err) = history::put(&mut self.world, copy, Some(after)) {
                self.output.error(format!("Could not do that: {err}"));
                let _ = self.world.destroy(copy);
                continue;
            }
            made.moves.push(Move {
                id: copy,
                before: None,
                after: Some(after),
            });
            made.copies.push(copy);
            made.pairs.push((id, copy));
            made.names.push(name);
        }
        made
    }

    /// A move let go with Ctrl held: what it moved goes back, and copies
    /// of the selection go where the move left it, as one undo step in
    /// place of the move's. The copies are selected. Anything else (a
    /// resize, a turn, a part moved that isn't in the selection) stays an
    /// ordinary drag.
    pub(super) fn copy_dragged(&mut self) {
        let Some(edit) = self.last_drag.take() else {
            return;
        };
        if self.playing() || self.sequence_previewing() || edit.kind != DragKind::Move {
            return;
        }
        let roots = self.selection_roots();
        let inside = |id: InstanceId| {
            roots
                .iter()
                .any(|&root| root == id || self.world.is_descendant_of(id, root))
        };
        if edit.parts.is_empty() || !edit.parts.iter().all(|(id, _)| inside(*id)) {
            return;
        }
        // The move is taken back, leaving nothing to undo for it: the copy
        // is the step.
        let Some(restored) = self.history.cancel_open(&mut self.world) else {
            return;
        };
        self.apply_history_texts(restored.texts);
        self.write_package_files(&restored.blobs);
        self.report_skipped(restored.skipped);
        let Copies {
            mut copies,
            moves,
            names,
            mut pairs,
        } = self.make_copies(roots, "copy");
        if copies.is_empty() {
            return;
        }
        // Each moved Instance's copy: the copies' trees are laid out as
        // their originals' (`World::duplicate`).
        let mut copy_of = HashMap::new();
        for &(original, copy) in &pairs {
            let from = std::iter::once(original).chain(self.world.descendants(original));
            let to = std::iter::once(copy).chain(self.world.descendants(copy));
            copy_of.extend(from.zip(to));
        }
        let mut properties = Vec::new();
        for (id, values) in edit.parts {
            let Some(&copy) = copy_of.get(&id) else {
                continue;
            };
            for (name, after) in values {
                let Some(before) = self
                    .world
                    .get(copy)
                    .and_then(|instance| instance.property(name))
                    .cloned()
                else {
                    continue;
                };
                if let Err(err) =
                    edits::set(&mut self.world, copy, Edit::Property(name, after.clone()))
                {
                    self.output
                        .error(format!("Could not move the copy: {err:#}"));
                    continue;
                }
                properties.push(PropertyEdit {
                    id: copy,
                    field: Field::Property(name),
                    before,
                    after,
                });
            }
        }
        let texts = self.reid_duplicates(&copies);
        let label = match names.as_slice() {
            [name] => format!("Copy {name}"),
            _ => format!("Copy {} items", names.len()),
        };
        self.history.record_files_tree_and_properties(
            &mut self.world,
            label,
            texts,
            moves,
            properties,
        );
        // As after Duplicate and a move: x5 now makes an array of it.
        pairs.reverse();
        copies.reverse();
        self.copy_run = Some(copy_array::CopyRun::new(pairs));
        self.dragged_parts = copies.clone();
        let primary = *copies.last().expect("not empty");
        self.selection = copies;
        self.selected = Some(primary);
        self.explorer.reveal(&self.world, primary);
    }
}
