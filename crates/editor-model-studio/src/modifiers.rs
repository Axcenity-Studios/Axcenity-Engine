//! The Model Studio's modifier stack (Phase 57): the Modifiers panel under
//! the object list, and the edits it makes. Adding, removing, reordering,
//! showing or hiding a modifier, or changing a setting, is an undo step
//! (a drag is one step); Apply bakes one into the mesh as one step.
//! The modifiers themselves are `mesh_edit`'s; Generate LODs is in the
//! Levels of detail fold (`lods.rs`).

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::{
    Axis, MAX_COPIES, MAX_LATTICE, MAX_LEVELS, MIN_LATTICE, Modifier, ModifierKind, Purpose,
    bend_toward, resize_lattice,
};
use eframe::egui;

use super::lattice::LatticeEdit;
use super::{Mode, StudioDoc};
use crate::responsive;
use crate::theme::{self, icons};
use crate::widgets;

impl StudioDoc {
    /// Puts `stack` on the active object. The first change is an undo step
    /// named `label`; the changes after it join that step until
    /// [`end_modifier_edit`](Self::end_modifier_edit), so a drag is one.
    pub fn set_modifiers(&mut self, label: &str, stack: Vec<Modifier>) {
        let object = self.active;
        if self.model.objects.get(object).is_none() {
            return;
        }
        if self.modifier_edit == Some((object, self.undo.len())) {
            self.revision += 1;
        } else {
            let before = self.snapshot();
            self.record(label, before);
            self.modifier_edit = Some((object, self.undo.len()));
        }
        self.model.objects[object].modifiers = stack;
    }

    /// The next stack change is a new undo step.
    pub fn end_modifier_edit(&mut self) {
        self.modifier_edit = None;
    }

    /// Apply: modifier `index` of the active object baked into its mesh
    /// (with its viewport settings) and taken off the stack, as one undo
    /// step. As in Blender, it runs on the mesh itself, without the
    /// modifiers before it.
    pub fn apply_modifier(&mut self, index: usize) -> Result<(), String> {
        let object = self
            .model
            .objects
            .get(self.active)
            .ok_or(tr("No object to apply it to"))?;
        let mesh = object.mesh.as_ref().ok_or(tr("A group has no mesh"))?;
        let modifier = object.modifiers.get(index).ok_or(tr("No such modifier"))?;
        let baked = modifier.kind.run(mesh, Purpose::Viewport)?;
        let label = tr_args("Apply {modifier}", &[("modifier", &modifier.kind.label())]);
        let before = self.snapshot();
        let object = &mut self.model.objects[self.active];
        object.mesh = Some(baked);
        object.modifiers.remove(index);
        // The mesh's numbers changed, so what was picked means nothing.
        self.selection.clear();
        self.record(&label, before);
        Ok(())
    }
}

/// The Modifiers panel for the active object. `errors` are the modifiers
/// that couldn't run last time, by place, and why; `lattice` is whose
/// points are being edited in the view.
pub(super) fn panel(
    ui: &mut egui::Ui,
    doc: &mut StudioDoc,
    errors: &[(usize, String)],
    editable: bool,
    lattice: &mut LatticeEdit,
    notices: &mut Vec<String>,
) {
    widgets::section_label(ui, tr("Modifiers"));
    let Some(object) = doc.model.objects.get(doc.active) else {
        return;
    };
    if object.mesh.is_none() {
        ui.weak(tr("Pick an object with a mesh."));
        return;
    }
    let palette = theme::palette(ui.ctx());
    let active = doc.active;
    let mut stack = object.modifiers.clone();
    let mut change: Option<String> = None;
    let mut apply = None;
    let mut points_on = false;
    ui.add_enabled_ui(editable, |ui| {
        axcenity_editor_kit::widgets::menu_button(
            ui,
            Some(icons::PLUS),
            tr("Add Modifier"),
            |ui| {
                for kind in ModifierKind::defaults() {
                    if ui.button(kind.label()).on_hover_text(tip(&kind)).clicked() {
                        change = Some(tr_args("Add {modifier}", &[("modifier", &kind.label())]));
                        stack.push(Modifier::new(kind));
                        ui.close();
                    }
                }
            },
        );
        let count = stack.len();
        let mut swap = None;
        let mut remove = None;
        for (index, modifier) in stack.iter_mut().enumerate() {
            ui.push_id(("studio modifier", index), |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    responsive::toolbar(ui, |ui| {
                        let (icon, tip) = if modifier.show {
                            (icons::EYE, tr("Shown in the view and the saved model"))
                        } else {
                            (
                                icons::EYE_SLASH,
                                tr("Hidden from the view and the saved model"),
                            )
                        };
                        if widgets::icon_button(ui, icon, tip, modifier.show).clicked() {
                            modifier.show = !modifier.show;
                            let verb = if modifier.show {
                                tr("Show")
                            } else {
                                tr("Hide")
                            };
                            change = Some(format!("{verb} {}", modifier.kind.label()));
                        }
                        ui.strong(modifier.kind.label());
                        if ui
                            .add_enabled(index > 0, egui::Button::new(icons::ARROW_UP))
                            .on_hover_text(tr("Move up"))
                            .clicked()
                        {
                            swap = Some(index - 1);
                        }
                        if ui
                            .add_enabled(index + 1 < count, egui::Button::new(icons::ARROW_DOWN))
                            .on_hover_text(tr("Move down"))
                            .clicked()
                        {
                            swap = Some(index);
                        }
                        if ui
                            .button(icons::CHECK)
                            .on_hover_text(tr("Apply: bake it into the mesh"))
                            .clicked()
                        {
                            apply = Some(index);
                        }
                        if ui.button(icons::X).on_hover_text(tr("Remove")).clicked() {
                            remove = Some(index);
                        }
                    });
                    if let Some((_, why)) = errors.iter().find(|(k, _)| *k == index) {
                        ui.colored_label(palette.warning, why);
                    }
                    if settings_ui(ui, &mut modifier.kind) {
                        change = Some(tr_args(
                            "Change {modifier}",
                            &[("modifier", &modifier.kind.label())],
                        ));
                    }
                    if let ModifierKind::Lattice { moves, .. } = &mut modifier.kind {
                        let on = lattice.editing == Some((active, index));
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(on, tr("Edit Points"))
                                .on_hover_text(tr(
                                    "Drag the lattice's points in the view to reshape the model (Object mode)",
                                ))
                                .clicked()
                            {
                                lattice.toggle(active, index);
                                points_on = !on;
                            }
                            let moved = moves.iter().any(|step| *step != [0.0; 3]);
                            if ui
                                .add_enabled(moved, egui::Button::new(tr("Reset Points")))
                                .on_hover_text(tr("Every point back where it started"))
                                .clicked()
                            {
                                moves.iter_mut().for_each(|step| *step = [0.0; 3]);
                                change = Some(tr("Reset Lattice Points").to_owned());
                            }
                        });
                    }
                });
            });
        }
        if swap.is_some() || remove.is_some() {
            // The lattice being edited may have moved in the stack.
            lattice.stop();
        }
        if let Some(upper) = swap {
            stack.swap(upper, upper + 1);
            change = Some(tr("Reorder Modifiers").to_owned());
        }
        if let Some(index) = remove {
            change = Some(tr_args(
                "Remove {modifier}",
                &[("modifier", &stack[index].kind.label())],
            ));
            stack.remove(index);
        }
    });
    if points_on {
        // Its points are dragged in Object mode.
        doc.set_mode(Mode::Object);
    }
    if let Some(label) = change {
        doc.set_modifiers(&label, stack);
    } else if let Some(index) = apply
        && let Err(why) = doc.apply_modifier(index)
    {
        notices.push(tr_args("Could not apply it: {why}", &[("why", &why)]));
    }
    // A drag or a typed number goes on changing the same step.
    let busy = ui.ctx().dragged_id().is_some()
        || ui.ctx().memory(|m| m.focused().is_some())
        || lattice.dragging();
    if !busy {
        doc.end_modifier_edit();
    }
}

fn length(ui: &mut egui::Ui, value: &mut f32, min: f32) -> bool {
    ui.add(
        egui::DragValue::new(value)
            .speed(0.01)
            .range(min..=10_000.0)
            .suffix(tr(" units")),
    )
    .changed()
}

/// A modifier's settings. True if one changed.
pub(super) fn settings_ui(ui: &mut egui::Ui, kind: &mut ModifierKind) -> bool {
    let mut changed = false;
    responsive::form(ui, "studio modifier settings", |ui| match kind {
        ModifierKind::Mirror {
            axis,
            clip,
            merge,
            merge_distance,
        } => {
            ui.label(tr("Axis"));
            ui.horizontal(|ui| {
                for option in Axis::ALL {
                    changed |= ui.radio_value(axis, option, option.label()).changed();
                }
            });
            ui.end_row();
            ui.label(tr("Clipping"));
            changed |= ui
                .checkbox(clip, "")
                .on_hover_text(tr("Keep vertices from crossing the mirror in Edit mode"))
                .changed();
            ui.end_row();
            ui.label(tr("Merge"));
            changed |= ui.checkbox(merge, "").changed();
            ui.end_row();
            ui.label(tr("Distance"));
            changed |= length(ui, merge_distance, 0.0);
            ui.end_row();
        }
        ModifierKind::Subdivision { viewport, export } => {
            ui.label(tr("Viewport levels"));
            changed |= ui
                .add(egui::DragValue::new(viewport).range(0..=MAX_LEVELS))
                .changed();
            ui.end_row();
            ui.label(tr("Export levels"));
            changed |= ui
                .add(egui::DragValue::new(export).range(0..=MAX_LEVELS))
                .on_hover_text(tr("The levels the saved model has"))
                .changed();
            ui.end_row();
        }
        ModifierKind::Array {
            count,
            offset,
            merge,
            merge_distance,
        } => {
            ui.label(tr("Count"));
            changed |= ui
                .add(egui::DragValue::new(count).range(1..=MAX_COPIES))
                .changed();
            ui.end_row();
            ui.label(tr("Offset"));
            ui.horizontal(|ui| {
                for value in offset.iter_mut() {
                    changed |= ui
                        .add(egui::DragValue::new(value).speed(0.01))
                        .on_hover_text(tr("In the mesh's own sizes: 1 puts copies side by side"))
                        .changed();
                }
            });
            ui.end_row();
            ui.label(tr("Merge"));
            changed |= ui.checkbox(merge, "").changed();
            ui.end_row();
            ui.label(tr("Distance"));
            changed |= length(ui, merge_distance, 0.0);
            ui.end_row();
        }
        ModifierKind::Solidify { thickness, offset } => {
            ui.label(tr("Thickness"));
            changed |= length(ui, thickness, -10_000.0);
            ui.end_row();
            ui.label(tr("Offset"));
            changed |= ui.add(egui::Slider::new(offset, -1.0..=1.0)).changed();
            ui.end_row();
        }
        ModifierKind::Bevel {
            width,
            segments,
            angle,
        } => {
            ui.label(tr("Width"));
            changed |= length(ui, width, 0.0);
            ui.end_row();
            ui.label(tr("Segments"));
            changed |= ui
                .add(egui::DragValue::new(segments).range(1..=64))
                .changed();
            ui.end_row();
            ui.label(tr("Angle"));
            changed |= ui
                .add(egui::Slider::new(angle, 0.0..=180.0).suffix("°"))
                .on_hover_text(tr("Edges sharper than this are beveled"))
                .changed();
            ui.end_row();
        }
        ModifierKind::Decimate { ratio } => {
            ui.label(tr("Ratio"));
            changed |= ui
                .add(egui::Slider::new(ratio, 0.01..=1.0))
                .on_hover_text(tr("The share of triangles kept"))
                .changed();
            ui.end_row();
        }
        ModifierKind::Triangulate => {
            ui.weak(tr("Every face cut into triangles."));
            ui.end_row();
        }
        ModifierKind::Bend {
            axis,
            toward,
            angle,
        } => {
            changed |= axis_row(ui, tr("Along"), axis, tr("The length that bends"));
            *toward = bend_toward(*axis, *toward);
            ui.label(tr("Toward"));
            ui.horizontal(|ui| {
                for option in Axis::ALL.into_iter().filter(|option| option != axis) {
                    changed |= ui.radio_value(toward, option, option.label()).changed();
                }
            });
            ui.end_row();
            changed |= angle_row(
                ui,
                angle,
                tr("How far it curls: 360° closes it into a ring"),
            );
        }
        ModifierKind::Twist { axis, angle } => {
            changed |= axis_row(ui, tr("Along"), axis, tr("The line it turns round"));
            changed |= angle_row(ui, angle, tr("How far the far end turns"));
        }
        ModifierKind::Taper { axis, end } => {
            changed |= axis_row(ui, tr("Along"), axis, tr("The length that narrows"));
            ui.label(tr("End size"));
            changed |= ui
                .add(egui::Slider::new(end, 0.0..=3.0))
                .on_hover_text(tr(
                    "The far end's size: 0 a point, 1 no change, 2 twice as wide",
                ))
                .changed();
            ui.end_row();
        }
        ModifierKind::Lattice { size, moves } => {
            ui.label(tr("Points"));
            let mut new_size = *size;
            ui.horizontal(|ui| {
                for (value, axis) in new_size.iter_mut().zip(Axis::ALL) {
                    ui.add(
                        egui::DragValue::new(value)
                            .range(MIN_LATTICE..=MAX_LATTICE)
                            .prefix(format!("{} ", axis.label())),
                    )
                    .on_hover_text(tr("Points along each side: more bend it in more places"));
                }
            });
            if new_size != *size {
                *moves = resize_lattice(*size, moves, new_size);
                *size = new_size;
                changed = true;
            }
            ui.end_row();
        }
    });
    changed
}

/// A row picking one of the object's axes.
fn axis_row(ui: &mut egui::Ui, label: &str, axis: &mut Axis, hover: &str) -> bool {
    let mut changed = false;
    ui.label(label).on_hover_text(hover);
    ui.horizontal(|ui| {
        for option in Axis::ALL {
            changed |= ui.radio_value(axis, option, option.label()).changed();
        }
    });
    ui.end_row();
    changed
}

/// An Angle row, in degrees, a whole turn either way.
fn angle_row(ui: &mut egui::Ui, angle: &mut f32, hover: &str) -> bool {
    ui.label(tr("Angle"));
    let changed = ui
        .add(egui::Slider::new(angle, -360.0..=360.0).suffix("°"))
        .on_hover_text(hover)
        .changed();
    ui.end_row();
    changed
}

/// What a modifier does, for the Add Modifier menu. A modifier changes
/// what's drawn and saved, never the mesh itself, until it's applied.
fn tip(kind: &ModifierKind) -> &'static str {
    match kind {
        ModifierKind::Mirror { .. } => {
            tr("A reflected copy across the object's middle: model one half, get both")
        }
        ModifierKind::Subdivision { .. } => {
            tr("Smooths the shape by splitting every face, so a few faces make a round surface")
        }
        ModifierKind::Array { .. } => tr("Copies in a row: fences, stairs, chains"),
        ModifierKind::Solidify { .. } => tr("Gives a flat surface thickness"),
        ModifierKind::Bevel { .. } => {
            tr("Rounds the sharp edges a little, so they catch the light")
        }
        ModifierKind::Decimate { .. } => tr("Fewer triangles, for a lighter model"),
        ModifierKind::Triangulate => tr("Cuts every face into triangles, as the game draws them"),
        ModifierKind::Bend { .. } => tr(
            "Curls it round an arc from its foot: arches, horns, bent pipes. Best on a mesh with many faces",
        ),
        ModifierKind::Twist { .. } => {
            tr("Turns it more and more along its length: twisted columns, rope, drill bits")
        }
        ModifierKind::Taper { .. } => tr("Narrows it toward one end: table legs, spires, tusks"),
        ModifierKind::Lattice { .. } => {
            tr("A cage of points round it: drag the points and the shape follows, smoothly")
        }
    }
}
