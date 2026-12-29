//! Single trees, bushes and rocks of tree lines and scatters (the pieces a
//! SplineScatter makes) selected, moved and deleted one by one, beside the
//! terrain's plants (the layout thread's walk, 2026-12-29: a box round a
//! few trees of a tree line took the whole line). The line makes its
//! pieces again whenever it changes, so a piece is kept by its line and
//! which spot or moved tree it is (`ScatterPiece`), and what's done to it
//! is written on the line by place: where a deleted tree grew in
//! `RemovedSpots`, where a moved one grew, where it was put and how it
//! looked in `MovedSpots` (`axcenity_procedural::scatter`), which the line
//! keeps each time it's made again, by the tree nearest where it grew.
//! Nothing is baked: the line stays a line.

use axcenity_procedural::{
    MOVED_SPOTS, Mark, Moved, REMOVED_SPOTS, Spot, hand_edits, write_moved, write_removed,
};

use super::*;
use crate::viewport::PieceDrag;

/// One piece of a tree line or scatter: the line and which of its spots or
/// moved trees it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ScatterPiece {
    pub scatter: InstanceId,
    pub spot: Spot,
}

/// A line a pieces drag moves: the line, its moved trees when the drag
/// started, and each dragged tree as it was then (moved where it stood).
pub(super) type DraggedLine = (InstanceId, Vec<Moved>, Vec<Moved>);

/// A pieces drag under way: the pieces selected when it started, and each
/// line it moves.
pub(super) type PieceDragState = (Vec<ScatterPiece>, Vec<DraggedLine>);

/// Groups `pieces` by their line, each line once, in the order first seen.
fn by_line(pieces: &[ScatterPiece]) -> Vec<(InstanceId, Vec<Spot>)> {
    let mut lines: Vec<(InstanceId, Vec<Spot>)> = Vec::new();
    for piece in pieces {
        match lines.iter_mut().find(|(line, _)| *line == piece.scatter) {
            Some((_, spots)) => spots.push(piece.spot),
            None => lines.push((piece.scatter, vec![piece.spot])),
        }
    }
    lines
}

/// `moved` without the tree that grew where `grown` is.
fn without(moved: &mut Vec<Moved>, grown: Vec2) {
    moved.retain(|tree| Mark::of(tree.from) != Mark::of(grown));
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
    /// Called each frame after the lines are made again, while no drag is
    /// under way.
    pub(in crate::app) fn keep_standing_pieces(&mut self) {
        if self.plants.piece_drag.is_some() {
            return;
        }
        let generators = &self.generators;
        self.plants.pieces.retain(|piece| {
            generators
                .scatter_piece(piece.scatter, piece.spot)
                .is_some()
        });
    }

    /// Writes where the selected pieces grew into their lines'
    /// RemovedSpots, so the lines leave the trees there out from now on (a
    /// moved one's move is dropped too). Returns how many were taken. Part
    /// of [`Self::delete_plants`]'s one undo step.
    pub(super) fn delete_pieces(&mut self) -> usize {
        let mut gone = 0;
        for (scatter, spots) in by_line(&std::mem::take(&mut self.plants.pieces)) {
            let grown: Vec<Vec2> = spots
                .iter()
                .filter_map(|&spot| {
                    let piece = self.generators.scatter_piece(scatter, spot)?;
                    Some(self.generators.scatter_placed(scatter, piece)?.grown)
                })
                .collect();
            let Some(line) = self.world.get(scatter) else {
                continue;
            };
            let (mut removed, mut moved) = hand_edits(line);
            for point in grown {
                without(&mut moved, point);
                if !removed
                    .iter()
                    .any(|&known| Mark::of(known) == Mark::of(point))
                {
                    removed.push(point);
                }
                gone += 1;
            }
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

    /// The selected pieces dragged across the ground: each becomes a moved
    /// tree in its line's MovedSpots, put where it stood when the drag
    /// started plus the drag's offset, and keeps its model, turn and scale.
    /// The drag is one undo step, "Move Plants" like a plant's.
    pub(in crate::app) fn drag_pieces(&mut self, drag: PieceDrag) {
        if self.playing() || self.plants.pieces.is_empty() {
            return;
        }
        if self.plants.piece_drag.is_none() {
            self.begin_plant_step("Move Plants");
            let mut lines: Vec<DraggedLine> = Vec::new();
            for (scatter, spots) in by_line(&self.plants.pieces) {
                let Some(line) = self.world.get(scatter) else {
                    continue;
                };
                let (_, was) = hand_edits(line);
                let dragged: Vec<Moved> = spots
                    .iter()
                    .filter_map(|&spot| {
                        let piece = self.generators.scatter_piece(scatter, spot)?;
                        let placed = self.generators.scatter_placed(scatter, piece)?;
                        let to = match spot {
                            Spot::Moved(_) => was
                                .iter()
                                .find(|tree| Mark::of(tree.from) == Mark::of(placed.grown))
                                .map_or(placed.grown, |tree| tree.to),
                            Spot::Grown(_) => placed.grown,
                        };
                        Some(Moved {
                            from: placed.grown,
                            to,
                            model: placed.model.clone(),
                            yaw: placed.yaw,
                            scale: placed.scale,
                        })
                    })
                    .collect();
                lines.push((scatter, was, dragged));
            }
            // From now on they're moved trees, named by where they grew.
            let before = std::mem::take(&mut self.plants.pieces);
            self.plants.pieces = lines
                .iter()
                .flat_map(|(scatter, _, dragged)| {
                    dragged.iter().map(|tree| ScatterPiece {
                        scatter: *scatter,
                        spot: Spot::Moved(Mark::of(tree.from)),
                    })
                })
                .collect();
            self.plants.piece_drag = Some((before, lines));
        }
        let Some((before, lines)) = self.plants.piece_drag.clone() else {
            return;
        };
        let by = Vec2::new(drag.to.x - drag.from.x, drag.to.z - drag.from.z);
        let still = by.length() < 1e-4;
        for (scatter, was, dragged) in lines {
            let mut moved = was.clone();
            if !still {
                for tree in dragged {
                    without(&mut moved, tree.from);
                    moved.push(Moved {
                        to: tree.to + by,
                        ..tree
                    });
                }
            }
            let _ =
                self.world
                    .set_property(scatter, MOVED_SPOTS, Value::String(write_moved(&moved)));
        }
        if drag.done {
            self.plants.piece_drag = None;
            if still {
                // Let go where it started, or Escape: nothing to undo, and
                // they're the trees they were.
                self.plants.before = None;
                self.plants.pieces = before;
            } else {
                self.end_plant_step();
            }
        }
    }

    /// Puts the selected pieces' lines back as they make themselves: every
    /// tree taken away or moved by hand returns, as one undo step.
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
