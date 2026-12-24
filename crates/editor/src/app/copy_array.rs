//! Copy arrays (`docs/editor/transforms.md`, Copy arrays): Duplicate
//! (Ctrl+D), move the copy, then type `x5` and press Enter for five copies
//! that far apart, or `/5` for five copies spread evenly between the
//! original and where the copy went. Typing another count straight after
//! changes the array instead of adding another. Each array is one undo
//! step on top of the move.

use axcenity_core::{InstanceId, Value, Vector3, World};
use axcenity_locale::tr;
use eframe::egui;

use super::*;
use crate::history::{self, Place};

/// The most copies of each object one array makes.
const MOST_COPIES: usize = 100;
/// The most objects (counting what's inside) one array makes.
const MOST_OBJECTS: usize = 2000;

/// A Duplicate whose copies may be moved and then made into an array.
#[derive(Clone, Debug, Default)]
pub(crate) struct CopyRun {
    /// Each original with its first copy, in selection order.
    pairs: Vec<(InstanceId, InstanceId)>,
    /// How far the copies were moved from their originals, once they
    /// have been, by one drag.
    step: Option<Vector3>,
    /// The undo step of that move.
    moved_in: u64,
    /// The array made from it, if one is: its undo step and every copy in
    /// it (the first copies too).
    array: Option<(u64, Vec<InstanceId>)>,
    /// A count being typed: `x5` or `/5`.
    pub typed: String,
}

impl CopyRun {
    /// The copies have been moved, so a count can follow.
    pub(super) fn ready(&self) -> bool {
        self.step.is_some()
    }

    pub(super) fn new(pairs: Vec<(InstanceId, InstanceId)>) -> Self {
        Self {
            pairs,
            ..Self::default()
        }
    }

    fn copies(&self) -> Vec<InstanceId> {
        match &self.array {
            Some((_, all)) => all.clone(),
            None => self.pairs.iter().map(|&(_, copy)| copy).collect(),
        }
    }
}

/// `x5` (five copies a step apart) or `/5` (five copies between): the
/// count and whether it divides.
pub fn typed_count(text: &str) -> Option<(usize, bool)> {
    let mut chars = text.trim().chars();
    let divide = match chars.next()? {
        'x' | 'X' | '*' => false,
        '/' => true,
        _ => return None,
    };
    let count: usize = chars.as_str().trim().parse().ok()?;
    (1..=MOST_COPIES)
        .contains(&count)
        .then_some((count, divide))
}

/// Where `id` stands and how it's turned: its own Position, else its
/// first part's.
fn anchor(world: &World, id: InstanceId) -> Option<(Vector3, Option<Vector3>)> {
    let here = |id: InstanceId| {
        let instance = world.get(id)?;
        let Some(Value::Vector3(at)) = instance.property("Position") else {
            return None;
        };
        let turn = match instance.property("Orientation") {
            Some(Value::Vector3(turn)) => Some(*turn),
            _ => None,
        };
        Some((*at, turn))
    };
    here(id).or_else(|| {
        world
            .descendants_iter(id)
            .find(|&part| {
                world
                    .get(part)
                    .is_some_and(|p| p.property("Size").is_some())
            })
            .and_then(here)
    })
}

fn length(a: Vector3) -> f32 {
    (a.x * a.x + a.y * a.y + a.z * a.z).sqrt()
}

fn minus(a: Vector3, b: Vector3) -> Vector3 {
    Vector3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

fn times(a: Vector3, by: f32) -> Vector3 {
    Vector3::new(a.x * by, a.y * by, a.z * by)
}

fn near(a: Vector3, b: Vector3) -> bool {
    length(minus(a, b)) < 1e-3
}

/// Moves everything in `id` that stands in the world (parts, and lights
/// or emitters not on a part) by `offset`. What sits on a part, such as an
/// Attachment, is placed relative to it and follows.
pub(super) fn move_by(world: &mut World, id: InstanceId, offset: Vector3) {
    let inside: Vec<InstanceId> = std::iter::once(id)
        .chain(world.descendants_iter(id))
        .collect();
    for id in inside {
        let Some(instance) = world.get(id) else {
            continue;
        };
        let Some(Value::Vector3(position)) = instance.property("Position").cloned() else {
            continue;
        };
        let is_part = instance.property("Size").is_some();
        let free = matches!(
            axcenity_scene::mount_of(world, instance),
            Some(axcenity_scene::Mount::Free { .. })
        );
        if is_part || free {
            let moved = Vector3::new(
                position.x + offset.x,
                position.y + offset.y,
                position.z + offset.z,
            );
            let _ = world.set_property(id, "Position", Value::Vector3(moved));
        }
    }
}

impl EditorApp {
    /// After a drag is let go: if it moved the copies Duplicate just made,
    /// all the same way and without turning them, an array can follow.
    pub(super) fn copy_run_after_drag(&mut self) {
        let Some(mut run) = self.copy_run.take() else {
            return;
        };
        let mut moved = self.selection_roots();
        let mut copies = run.copies();
        moved.sort();
        copies.sort();
        if run.step.is_some() || moved != copies {
            return;
        }
        let mut step: Option<Vector3> = None;
        for &(original, copy) in &run.pairs {
            let (Some((from, turn_from)), Some((to, turn_to))) =
                (anchor(&self.world, original), anchor(&self.world, copy))
            else {
                return;
            };
            let this = minus(to, from);
            let same_turn = match (turn_from, turn_to) {
                (Some(a), Some(b)) => near(a, b),
                _ => true,
            };
            if !same_turn || step.is_some_and(|step| !near(step, this)) {
                return;
            }
            step = Some(this);
        }
        if let Some(step) = step.filter(|&step| length(step) > 1e-4) {
            run.step = Some(step);
            run.moved_in = self.history.last_number();
            self.copy_run = Some(run);
            self.output.info(tr(
                "Copy moved. Type x5 and press Enter for five copies this far apart, or /5 \
                 for five spread evenly up to here.",
            ));
        }
    }

    /// Takes a count typed after a copy was moved, and Enter or Escape
    /// for it. Returns whether one is being typed, so the tools' keys,
    /// Enter and Delete aren't taken too.
    pub(super) fn copy_array_keys(&mut self, ctx: &egui::Context) -> bool {
        let newest = self.history.step_numbers().0.first().copied();
        let Some(run) = self.copy_run.as_mut() else {
            return false;
        };
        if run.step.is_none() {
            return false;
        }
        // Only straight after the move, or the array made from it.
        let last = run.array.as_ref().map_or(run.moved_in, |(step, _)| *step);
        if newest != Some(last) {
            self.copy_run = None;
            return false;
        }
        if ctx.egui_wants_keyboard_input() {
            return false;
        }
        let typed = &mut run.typed;
        ctx.input_mut(|input| {
            input.events.retain(|event| match event {
                egui::Event::Text(text) => {
                    let before = typed.len();
                    for c in text.chars() {
                        if typed.is_empty() {
                            if matches!(c, 'x' | 'X' | '*' | '/') {
                                typed.push(c);
                            }
                        } else if c.is_ascii_digit() {
                            typed.push(c);
                        }
                    }
                    typed.len() == before
                }
                egui::Event::Key {
                    key: egui::Key::Backspace,
                    pressed: true,
                    ..
                } if !typed.is_empty() => {
                    typed.pop();
                    false
                }
                _ => true,
            })
        });
        if run.typed.is_empty() {
            return false;
        }
        let pressed = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if pressed(egui::Key::Escape) {
            run.typed.clear();
            return true;
        }
        if pressed(egui::Key::Enter) {
            let typed = std::mem::take(&mut run.typed);
            match typed_count(&typed) {
                Some((count, divide)) => self.copy_array(count, divide),
                None => self.output.warning(tr(
                    "Copies: type x and a number (x5) for copies that far apart, or / and a \
                     number (/5) for copies spread up to the moved one.",
                )),
            }
        }
        true
    }

    /// Makes `count` copies a move's step apart, or (`divide`) spread
    /// evenly over it, as one undo step, replacing an array just made.
    pub(super) fn copy_array(&mut self, count: usize, divide: bool) {
        let Some(run) = self.copy_run.clone() else {
            return;
        };
        let Some(step) = run.step else {
            return;
        };
        if run.array.is_some() && !self.step_world(true) {
            return;
        }
        if let Some(run) = self.copy_run.as_mut() {
            run.array = None;
        }
        let size: usize = run
            .pairs
            .iter()
            .map(|&(original, _)| 1 + self.world.descendants_iter(original).count())
            .sum();
        if size * count > MOST_OBJECTS {
            self.output.warning(format!(
                "{} {}",
                tr("Copies: that would make too many objects at once."),
                axcenity_locale::tr_args(
                    "At most {count} objects at a time.",
                    &[("count", &MOST_OBJECTS)]
                )
            ));
            return;
        }
        let gap = if divide {
            times(step, 1.0 / count as f32)
        } else {
            step
        };
        if count == 1 && !divide {
            // Back to the one copy that was moved.
            self.select_copies(run.pairs.iter().map(|&(_, copy)| copy).collect());
            return;
        }
        let before = self.world.clone();
        let mut all = Vec::new();
        for &(_, copy) in &run.pairs {
            move_by(&mut self.world, copy, minus(gap, step));
            all.push(copy);
            let Some(name) = self.world.get(copy).map(|c| c.name().to_owned()) else {
                continue;
            };
            let mut previous = copy;
            for k in 2..=count {
                let Some(place) = history::place_of(&self.world, previous) else {
                    break;
                };
                let Ok(made) = self.world.duplicate(copy) else {
                    break;
                };
                let made_name = tree::unique_name(&self.world, place.parent, &name);
                let _ = self.world.set_name(made, made_name);
                let after = Place {
                    parent: place.parent,
                    index: place.index + 1,
                };
                if history::put(&mut self.world, made, Some(after)).is_err() {
                    let _ = self.world.destroy(made);
                    break;
                }
                move_by(&mut self.world, made, times(gap, (k - 1) as f32));
                all.push(made);
                previous = made;
            }
        }
        let label = if divide {
            format!("Copy array /{count}")
        } else {
            format!("Copy array x{count}")
        };
        self.history.record_world(&mut self.world, label, before);
        self.history.seal();
        let made_in = self.history.last_number();
        if let Some(run) = self.copy_run.as_mut() {
            run.array = Some((made_in, all.clone()));
        }
        self.select_copies(all);
        self.generate_frame();
    }

    fn select_copies(&mut self, copies: Vec<InstanceId>) {
        self.selected = copies.last().copied();
        self.selection = copies;
    }

    /// The count being typed, by the Scene view's bottom left corner.
    pub(super) fn copy_array_label(&self, ctx: &egui::Context, rect: egui::Rect) {
        let Some(run) = self.copy_run.as_ref().filter(|run| !run.typed.is_empty()) else {
            return;
        };
        let text = format!("{} {} ⏎", tr("Copies"), run.typed);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("copy array count"),
        ));
        let font = egui::FontId::proportional(crate::theme::type_scale::BODY);
        let galley = painter.layout_no_wrap(text, font, crate::theme::overlay::MEASURE);
        let place = rect.left_bottom() + egui::vec2(16.0, -16.0 - galley.size().y);
        let back = egui::Rect::from_min_size(place, galley.size()).expand2(egui::vec2(6.0, 3.0));
        painter.rect_filled(back, 4, crate::theme::overlay::LABEL_BACK);
        painter.galley(place, galley, crate::theme::overlay::MEASURE);
    }
}
