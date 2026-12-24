//! Cut lines in Sculpt mode (`mesh_edit::cut_lines`, ZBrush-style stage
//! 8). With **Draw cut lines** on, dragging across the view draws a line
//! instead of sculpting, its shaded side the one cut (Ctrl swaps sides);
//! letting go cuts straight through the object along it, away from the
//! eye. **Trim** cuts the shaded side away and closes the cut; **Split**
//! cuts the object into two closed parts, the shaded one a new region; and
//! **Hide Side** hides the shaded side (Show All brings it back). Trim and
//! Split are one undo step each; hiding isn't one, as with the areas.

use axcenity_locale::{tr, tr_args};
use axcenity_mesh_edit::Plane;
use axcenity_mesh_edit::cut_lines::{CutError, plane_through, split, trim};
use eframe::egui;

use super::ModelStudio;
use super::regions::AreaAction;
use super::sculpt_layers::merged_note;
use crate::screen::Screen;
use crate::theme;
use crate::widgets;

/// Lines shorter than this, in points, cut nothing.
const SHORTEST: f32 = 4.0;

/// What letting go of a cut line does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CutAction {
    #[default]
    Trim,
    Split,
    Hide,
}

impl CutAction {
    pub const ALL: [CutAction; 3] = [CutAction::Trim, CutAction::Split, CutAction::Hide];

    pub fn label(self) -> &'static str {
        match self {
            CutAction::Trim => tr("Trim"),
            CutAction::Split => tr("Split"),
            CutAction::Hide => tr("Hide Side"),
        }
    }

    fn tip(self) -> &'static str {
        match self {
            CutAction::Trim => tr("Cut the shaded side away and close the cut"),
            CutAction::Split => {
                tr("Cut through into two closed parts; the shaded one becomes a region of its own")
            }
            CutAction::Hide => tr("Hide the shaded side (Show All brings it back)"),
        }
    }
}

/// The cut line tool's settings, and the line being drawn.
#[derive(Clone, Debug, Default)]
pub struct CutLineTool {
    /// Dragging draws cut lines instead of sculpting.
    pub on: bool,
    pub action: CutAction,
    /// The line so far, on the view: where it started and where it is.
    drag: Option<(egui::Pos2, egui::Pos2)>,
}

/// The side of the line from `from` to `to` that's cut: to its right as it
/// was drawn, or with `swap` its left. A step that way, on the view.
fn cut_side(from: egui::Pos2, to: egui::Pos2, swap: bool) -> egui::Vec2 {
    let along = (to - from).normalized();
    let right = egui::vec2(-along.y, along.x);
    if swap { -right } else { right }
}

/// The part of `rect` on the `side` of the line through `from` (`side`
/// is a step across it, on the view)
/// (the rectangle clipped by the line, Sutherland-Hodgman style).
fn shaded(rect: egui::Rect, from: egui::Pos2, side: egui::Vec2) -> Vec<egui::Pos2> {
    let distance = |p: egui::Pos2| (p - from).dot(side);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    let mut out = Vec::new();
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let (da, db) = (distance(a), distance(b));
        if da >= 0.0 {
            out.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            out.push(a + (b - a) * (da / (da - db)));
        }
    }
    out
}

impl ModelStudio {
    /// What the mouse does in the view while Draw cut lines is on: press,
    /// drag and let go cuts along the line. False if it's off.
    pub(super) fn cut_line_in_view(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
    ) -> bool {
        if !self.sculpt.cut.on {
            self.sculpt.cut.drag = None;
            return false;
        }
        let (pointer, pressed, down, swap) = ui.input(|input| {
            (
                input.pointer.latest_pos(),
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.modifiers.command,
            )
        });
        let over =
            pointer.is_some_and(|at| response.rect.contains(at)) && response.contains_pointer();
        let cut = &mut self.sculpt.cut;
        match (&mut cut.drag, pointer) {
            (None, Some(at)) if pressed && over => cut.drag = Some((at, at)),
            (Some((_, end)), Some(at)) if down => *end = at,
            _ => {}
        }
        if let Some((from, to)) = cut.drag
            && !down
        {
            cut.drag = None;
            if from.distance(to) >= SHORTEST {
                self.use_cut_line(screen, from, to, swap);
            }
        }
        if let Some((from, to)) = self.sculpt.cut.drag
            && from.distance(to) >= SHORTEST
        {
            let accent = theme::palette(ui.ctx()).accent;
            let painter = ui.painter_at(response.rect);
            let side = cut_side(from, to, swap);
            painter.add(egui::Shape::convex_polygon(
                shaded(response.rect, from, side),
                egui::Color32::from_black_alpha(70),
                egui::Stroke::NONE,
            ));
            painter.line_segment([from, to], egui::Stroke::new(3.0, egui::Color32::WHITE));
            painter.line_segment([from, to], egui::Stroke::new(1.5, accent));
        }
        true
    }

    /// Cuts along the line from `from` to `to` on the view (its shaded
    /// side: right as drawn, or with `swap` left) by the tool's action.
    pub fn use_cut_line(
        &mut self,
        screen: &Screen,
        from: egui::Pos2,
        to: egui::Pos2,
        swap: bool,
    ) -> bool {
        let (a, b) = (screen.ray(from), screen.ray(to));
        let Some(mut plane) = plane_through((a.origin, a.direction), (b.origin, b.direction))
        else {
            return false;
        };
        // The shaded side is the plane's above.
        let off = screen.ray(from + (to - from) * 0.5 + cut_side(from, to, swap) * 20.0);
        let probe = off.origin + off.direction;
        if plane.normal.dot(probe) < plane.offset {
            plane = Plane {
                normal: -plane.normal,
                offset: -plane.offset,
            };
        }
        let action = self.sculpt.cut.action;
        if action == CutAction::Hide {
            return self.change_mask_or_hidden(AreaAction::Hide, |sculpt| {
                sculpt.hide_where(|p| plane.normal.dot(p) > plane.offset, false)
            });
        }
        let Some(doc) = &mut self.doc else {
            return false;
        };
        let Some(object) = doc.model.objects.get(doc.active) else {
            return false;
        };
        let Some(mesh) = object.mesh.as_ref() else {
            return false;
        };
        let regions = object.regions();
        let result = match action {
            CutAction::Split => split(mesh, regions, plane),
            _ => trim(mesh, regions, plane),
        };
        let label = action.label();
        self.sculpt.status = Some(match result {
            Ok(cut) => {
                let faces = cut.mesh.face_count();
                let done = tr_args(
                    "{label}: {faces} faces",
                    &[("label", &label), ("faces", &faces)],
                );
                if doc.put_mesh(label, cut.mesh, cut.regions) {
                    format!("{done}. {}", merged_note(label))
                } else {
                    done
                }
            }
            Err(CutError::Misses) => tr("The line doesn't cross the object").to_owned(),
            Err(CutError::TakesAll) => tr("That would cut all of it away").to_owned(),
        });
        true
    }

    /// The Cut Lines section of the Sculpt panel.
    pub(super) fn cut_lines_ui(&mut self, ui: &mut egui::Ui) {
        widgets::section_label(ui, tr("Cut Lines"));
        let cut = &mut self.sculpt.cut;
        if ui
            .checkbox(&mut cut.on, tr("Draw cut lines"))
            .on_hover_text(tr(
                "Dragging draws a line across the view instead of sculpting; letting go cuts \
                 straight through the object along it",
            ))
            .changed()
            && cut.on
        {
            // One drawing tool at a time.
            self.sculpt.area.on = false;
            self.sculpt.curve.on = false;
        }
        let cut = &mut self.sculpt.cut;
        if cut.on {
            ui.horizontal_wrapped(|ui| {
                for action in CutAction::ALL {
                    ui.selectable_value(&mut cut.action, action, action.label())
                        .on_hover_text(action.tip());
                }
            });
            ui.weak(tr(
                "The shaded side of the line is the one cut; hold Ctrl to cut the other side.",
            ));
        }
    }
}
