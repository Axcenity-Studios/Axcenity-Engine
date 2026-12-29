//! Single trees, bushes and rocks of tree lines and scatters (the pieces a
//! SplineScatter makes) selected, moved and deleted one by one, beside the
//! terrain's plants (the layout thread's walk, 2026-12-29: a box round a
//! few trees of a tree line took the whole line). The line makes its
//! pieces again whenever it changes, so a piece is kept by its line and
//! its spot's number (`ScatterPiece`), and what's done to it is written on
//! the line: a deleted spot in `RemovedSpots`, a moved one in `MovedSpots`
//! (`axcenity_procedural::scatter`), which the line keeps each time it's
//! made again. Nothing is baked: the line stays a line.

use axcenity_procedural::{
    MOVED_SPOTS, REMOVED_SPOTS, hand_edits, parse_moved, write_moved, write_removed,
};

use super::*;
use crate::viewport::PieceDrag;

/// One piece of a tree line or scatter: the line and its spot's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ScatterPiece {
    pub scatter: InstanceId,
    pub spot: usize,
}

/// A line a pieces drag moves: the line, the spots of it dragged, and its
/// MovedSpots when the drag started.
pub(super) type DraggedLine = (InstanceId, Vec<usize>, Vec<(usize, Vec2)>);

/// Groups `pieces` by their line, each line once, in the order first seen.
fn by_line(pieces: &[ScatterPiece]) -> Vec<(InstanceId, Vec<usize>)> {
    let mut lines: Vec<(InstanceId, Vec<usize>)> = Vec::new();
    for piece in pieces {
        match lines.iter_mut().find(|(line, _)| *line == piece.scatter) {
            Some((_, spots)) => spots.push(piece.spot),
            None => lines.push((piece.scatter, vec![piece.spot])),
        }
    }
    lines
}

impl EditorApp {
    /// The piece the Scene View shows as `part`, if a line made it.
    pub(in crate::app) fn scatter_piece_of(&self, part: InstanceId) -> Option<ScatterPiece> {
        let scatter = crate::viewport::scatter_of(&self.world, part)?;
        let spot = self.generators.scatter_spot(scatter, part)?;
        Some(ScatterPiece { scatter, spot })
    }

    /// The parts standing for the selected pieces now, for the Scene View.
    pub(in crate::app) fn piece_parts(&self) -> Vec<InstanceId> {
        self.plants
            .pieces
            .iter()
            .filter_map(|piece| self.generators.scatter_piece(piece.scatter, piece.spot))
            .collect()
    }

    /// A piece of a line clicked in the Scene View: it becomes the
    /// selection, or with Shift or Ctrl (Cmd) it's added, or taken out if
    /// it was in it, like a plant.
    pub(in crate::app) fn select_piece_clicked(
        &mut self,
        piece: ScatterPiece,
        modifiers: egui::Modifiers,
    ) {
        if modifiers.shift || modifiers.command {
            if let Some(at) = self.plants.pieces.iter().position(|known| *known == piece) {
                self.plants.pieces.remove(at);
            } else {
                self.plants.pieces.push(piece);
            }
        } else {
            self.select_many(Vec::new());
            self.plants.picked.clear();
            self.plants.grass.clear();
            self.plants.pieces = vec![piece];
        }
        self.plants.with = self.selection.clone();
    }

    /// The pieces a selection box reached (as the Scene View's parts), by
    /// its mode, after the Instances and plants it reached.
    pub(in crate::app) fn select_boxed_pieces(&mut self, parts: &[InstanceId], mode: BoxMode) {
        let pieces: Vec<ScatterPiece> = parts
            .iter()
            .filter_map(|&part| self.scatter_piece_of(part))
            .collect();
        match mode {
            BoxMode::Replace => self.plants.pieces = pieces,
            BoxMode::Add => {
                for piece in pieces {
                    if !self.plants.pieces.contains(&piece) {
                        self.plants.pieces.push(piece);
                    }
                }
            }
            BoxMode::Remove => self.plants.pieces.retain(|known| !pieces.contains(known)),
        }
        self.plants.with = self.selection.clone();
    }

    /// Drops the selected pieces whose line has gone or whose spot was
    /// taken away (undo, a delete, a line changed so the spot isn't there).
    pub(super) fn keep_standing_pieces(&mut self) {
        let generators = &self.generators;
        self.plants.pieces.retain(|piece| {
            generators
                .scatter_piece(piece.scatter, piece.spot)
                .is_some()
        });
    }

    /// Writes the selected pieces' spots into their lines' RemovedSpots, so
    /// the lines leave them empty from now on. Returns how many were taken.
    /// Part of [`Self::delete_plants`]'s one undo step.
    pub(super) fn delete_pieces(&mut self) -> usize {
        let mut gone = 0;
        for (scatter, spots) in by_line(&std::mem::take(&mut self.plants.pieces)) {
            let Some(line) = self.world.get(scatter) else {
                continue;
            };
            let (mut removed, moved) = hand_edits(line);
            for spot in spots {
                if let Err(at) = removed.binary_search(&spot) {
                    removed.insert(at, spot);
                    gone += 1;
                }
            }
            // A spot taken away needs no move.
            let moved: Vec<_> = moved
                .into_iter()
                .filter(|(spot, _)| removed.binary_search(spot).is_err())
                .collect();
            let _ = self.world.set_property(
                scatter,
                REMOVED_SPOTS,
                Value::String(write_removed(&removed)),
            );
            let _ =
                self.world
                    .set_property(scatter, MOVED_SPOTS, Value::String(write_moved(&moved)));
        }
        gone
    }

    /// The selected pieces dragged across the ground: each line's
    /// MovedSpots gets the drag's offset added to the moves its selected
    /// spots had when it started. The drag is one undo step, "Move Plants"
    /// like a plant's.
    pub(in crate::app) fn drag_pieces(&mut self, drag: PieceDrag) {
        if self.playing() || self.plants.pieces.is_empty() {
            return;
        }
        if self.plants.piece_drag.is_none() {
            self.begin_plant_step("Move Plants");
            let lines = by_line(&self.plants.pieces)
                .into_iter()
                .filter_map(|(scatter, spots)| {
                    let line = self.world.get(scatter)?;
                    let moved = match line.property(MOVED_SPOTS) {
                        Some(Value::String(text)) => parse_moved(text),
                        _ => Vec::new(),
                    };
                    Some((scatter, spots, moved))
                })
                .collect();
            self.plants.piece_drag = Some(lines);
        }
        let Some(lines) = self.plants.piece_drag.clone() else {
            return;
        };
        let by = Vec2::new(drag.to.x - drag.from.x, drag.to.z - drag.from.z);
        for (scatter, spots, was) in lines {
            let mut moved = was.clone();
            for spot in spots {
                let had = was
                    .iter()
                    .find(|(known, _)| *known == spot)
                    .map_or(Vec2::ZERO, |(_, offset)| *offset);
                moved.retain(|(known, _)| *known != spot);
                moved.push((spot, had + by));
            }
            moved.sort_by_key(|(spot, _)| *spot);
            let _ =
                self.world
                    .set_property(scatter, MOVED_SPOTS, Value::String(write_moved(&moved)));
        }
        if drag.done {
            self.plants.piece_drag = None;
            if by.length() < 1e-4 {
                // Let go where it started, or Escape: nothing to undo.
                self.plants.before = None;
            } else {
                self.end_plant_step();
            }
        }
    }

    /// Puts the selected pieces' lines back as they make themselves: every
    /// spot taken away or moved by hand returns, as one undo step.
    pub(in crate::app) fn put_lines_back(&mut self, lines: &[InstanceId]) {
        if self.playing() {
            return;
        }
        let before = self.world.clone();
        let mut changed = false;
        for &scatter in lines {
            for key in [REMOVED_SPOTS, MOVED_SPOTS] {
                if matches!(
                    self.world.get(scatter).and_then(|line| line.property(key)),
                    Some(Value::String(text)) if !text.is_empty()
                ) {
                    let _ = self
                        .world
                        .set_property(scatter, key, Value::String(String::new()));
                    changed = true;
                }
            }
        }
        if changed {
            self.history
                .record_world(&mut self.world, "Put Back Plants".to_owned(), before);
        }
    }

    /// The Properties panel for selected pieces of tree lines and scatters:
    /// what they are, the line they're in, and Delete.
    pub(in crate::app) fn piece_panel(&mut self, ui: &mut egui::Ui) {
        let Some(&last) = self.plants.pieces.last() else {
            return;
        };
        let palette = theme::palette(ui.ctx());
        let count = self.plants.pieces.len();
        let lines: Vec<InstanceId> = by_line(&self.plants.pieces)
            .into_iter()
            .map(|(line, _)| line)
            .collect();
        let line_name = |id: InstanceId| {
            self.world
                .get(id)
                .map(|line| line.name().to_owned())
                .unwrap_or_default()
        };
        let title = if count == 1 {
            self.generators
                .scatter_piece(last.scatter, last.spot)
                .and_then(|part| self.world.get(part))
                .map(|part| part.name().to_owned())
                .unwrap_or_default()
        } else {
            tr_args("{count} plants", &[("count", &count)])
        };
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(icons::TREE).color(palette.text_weak));
            ui.label(egui::RichText::new(title).strong());
        });
        let note = if lines.len() == 1 {
            tr_args(
                "In the line {name}. Drag it to move it, or press Delete: the line keeps the \
                 change each time it's made again.",
                &[("name", &line_name(lines[0]))],
            )
        } else {
            tr(
                "In tree lines or scatters. Drag them to move them, or press Delete: each line \
                 keeps the change each time it's made again.",
            )
            .to_owned()
        };
        ui.label(egui::RichText::new(note).color(palette.text_weak).small());
        if lines.len() == 1 {
            let name = line_name(lines[0]);
            if ui
                .link(tr_args("Select its line, {name}", &[("name", &name)]))
                .clicked()
            {
                self.select_many(vec![lines[0]]);
                return;
            }
        }
        let edited = lines.iter().any(|&line| {
            self.world.get(line).is_some_and(|line| {
                let (removed, moved) = hand_edits(line);
                !removed.is_empty() || !moved.is_empty()
            })
        });
        ui.add_space(theme::space::S);
        ui.horizontal_wrapped(|ui| {
            let delete = if count == 1 {
                tr("Delete Plant").to_owned()
            } else {
                tr_args("Delete {count} Plants", &[("count", &count)])
            };
            if ui
                .add(crate::widgets::button(
                    crate::widgets::Role::Secondary,
                    Some(icons::TRASH),
                    &delete,
                    &palette,
                ))
                .clicked()
            {
                self.delete_plants();
            }
            if edited
                && ui
                    .add(crate::widgets::button(
                        crate::widgets::Role::Secondary,
                        None,
                        tr("Put Line Back"),
                        &palette,
                    ))
                    .on_hover_text(tr(
                        "Brings back every plant of the line taken away or moved by hand.",
                    ))
                    .clicked()
            {
                self.put_lines_back(&lines);
            }
        });
    }
}
