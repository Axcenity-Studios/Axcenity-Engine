//! Box selection in the Scene View, as Unreal's marquee: Ctrl+Alt+left-drag
//! (Cmd+Option on macOS) draws a box, and letting go selects every part and
//! light icon it reaches. With Shift held too, they're added to the
//! selection instead.

use super::*;

/// Points the mouse must move before a box selects anything, so a
/// Ctrl+Alt click on its own leaves the selection alone.
const MIN_BOX_POINTS: f32 = 4.0;

/// A selection box being dragged: where the left button went down.
#[derive(Clone, Copy, Debug)]
pub(super) struct BoxDrag {
    from: egui::Pos2,
}

/// What a box selection picked when it was let go, for the app to select.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxSelected {
    /// What to select, each once.
    pub ids: Vec<InstanceId>,
    /// Shift was held: add to the selection rather than replace it.
    pub add: bool,
}

/// True when `modifiers` start a box selection: Ctrl (Cmd) and Alt
/// (Option) together, with or without Shift.
pub(super) fn starts_box(modifiers: egui::Modifiers) -> bool {
    modifiers.command && modifiers.alt
}

impl Viewport {
    /// Starts, draws or ends a selection box. Returns whether the box has
    /// the left button this frame (so nothing else takes the press), and
    /// what it picked on the frame it's let go.
    pub(super) fn box_select_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        world: &World,
        lights: &[(LightMarker, egui::Pos2)],
    ) -> (bool, Option<BoxSelected>) {
        let (pressed, down, pointer, origin, modifiers, escape) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.pointer.primary_down(),
                input.pointer.latest_pos(),
                input.pointer.press_origin(),
                input.modifiers,
                input.key_pressed(egui::Key::Escape),
            )
        });
        if self.box_drag.is_none()
            && pressed
            && starts_box(modifiers)
            && response.contains_pointer()
            && let Some(from) = origin.or(pointer)
        {
            self.box_drag = Some(BoxDrag { from });
        }
        let Some(drag) = self.box_drag else {
            return (false, None);
        };
        // Escape lets go without selecting anything.
        if escape {
            self.box_drag = None;
            return (true, None);
        }
        let Some(to) = pointer else {
            return (true, None);
        };
        if down {
            ui.ctx().request_repaint();
            return (true, None);
        }
        self.box_drag = None;
        let area = egui::Rect::from_two_pos(drag.from, to);
        if area.width() < MIN_BOX_POINTS && area.height() < MIN_BOX_POINTS {
            return (true, None);
        }
        let ids = self.boxed(world, screen, area, lights);
        (
            true,
            Some(BoxSelected {
                ids,
                add: modifiers.shift,
            }),
        )
    }

    /// The box being dragged, on screen, to draw.
    pub(super) fn box_being_dragged(&self, ui: &egui::Ui) -> Option<egui::Rect> {
        let drag = self.box_drag?;
        let to = ui.input(|input| input.pointer.latest_pos())?;
        Some(egui::Rect::from_two_pos(drag.from, to))
    }

    /// Everything a click could pick that the screen box `area` reaches:
    /// parts partly inside it (by their drawn box), and free lights whose
    /// icon is inside it. As with a click, a road's piece or a scattered
    /// tree stands for what made it and a character's part for the
    /// character, and what's locked or in a hidden layer is left out.
    pub(super) fn boxed(
        &self,
        world: &World,
        screen: &Screen,
        area: egui::Rect,
        lights: &[(LightMarker, egui::Pos2)],
    ) -> Vec<InstanceId> {
        let corners = [
            area.left_top(),
            area.right_top(),
            area.right_bottom(),
            area.left_bottom(),
        ]
        .map(|corner| screen.ray(corner));
        let parts =
            axcenity_scene::parts_in_screen_box(world, corners, |id| self.unpickable(world, id));
        let icons = lights
            .iter()
            .filter(|(_, at)| area.contains(*at))
            .map(|(marker, _)| marker.id)
            .filter(|&id| !self.unpickable(world, id));
        let mut picked = Vec::new();
        for id in parts.into_iter().chain(icons) {
            let id = axcenity_core::spline::generator_of(world, id).unwrap_or(id);
            let id = input::character_model_of(world, id).unwrap_or(id);
            if !picked.contains(&id) {
                picked.push(id);
            }
        }
        picked
    }
}

/// Draws the selection box: a light fill and an outline in the selection
/// color.
pub(super) fn paint(painter: &egui::Painter, area: egui::Rect) {
    painter.rect_filled(area, 0.0, SELECTION_COLOR.gamma_multiply(0.12));
    painter.rect_stroke(
        area,
        0.0,
        egui::Stroke::new(1.0, SELECTION_COLOR),
        egui::StrokeKind::Inside,
    );
}
