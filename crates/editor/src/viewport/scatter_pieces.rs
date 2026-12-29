//! The single trees, bushes and rocks of a tree line or scatter (a
//! SplineScatter's pieces) in the Scene View. A click or a box picks one
//! piece rather than the whole line, a selected one gets the blue box, and
//! a drag that starts on a selected one moves the selected pieces across
//! the ground. The pieces are made again whenever the line changes, so the
//! app keeps them by which spot or moved tree they are
//! (`app/plant_selection.rs`) and gives the Scene View the pieces standing
//! for them each frame.

use super::*;

/// The SplineScatter that made `id`, if one did.
pub(crate) fn scatter_of(world: &World, id: InstanceId) -> Option<InstanceId> {
    axcenity_core::spline::generator_of(world, id)
        .filter(|&maker| world.get(maker).map(Instance::class) == Some(ClassName::SplineScatter))
}

/// The selected pieces being dragged across the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceDrag {
    /// Where the drag started, on the level of the grabbed piece's base.
    pub from: Vec3,
    /// Where the mouse is now, on that level.
    pub to: Vec3,
    /// True on the frame the button is let go, which ends the undo step.
    pub done: bool,
}

/// Where `ray` meets the level plane at height `y`, ahead of it.
fn on_level(ray: axcenity_scene::Ray, y: f32) -> Option<Vec3> {
    if ray.direction.y.abs() < 1e-5 {
        return None;
    }
    let distance = (y - ray.origin.y) / ray.direction.y;
    (distance > 0.0).then(|| ray.at(distance))
}

impl Viewport {
    /// The piece a drag starting now began on, if it's one of the selected
    /// `pieces`: where on the level of its base the drag starts.
    pub(super) fn press_on_selected_piece(
        &self,
        ui: &egui::Ui,
        world: &World,
        screen: &Screen,
        pieces: &[InstanceId],
    ) -> Option<Vec3> {
        if pieces.is_empty() {
            return None;
        }
        let at = ui.input(|input| input.pointer.press_origin())?;
        let ray = screen.ray(at);
        let hit = self.pick_unlocked(world, ray)?;
        if !pieces.contains(&hit.part) {
            return None;
        }
        let instance = world.get(hit.part)?;
        let position = instance.property("Position")?.as_vector3()?;
        let size = instance.property("Size")?.as_vector3()?;
        on_level(ray, position.y - size.y / 2.0)
    }

    /// Starts, continues and ends dragging the selected pieces. `grab` is
    /// where a drag starting this frame began on a selected piece. Returns
    /// whether a piece drag has the left button, and how far it's gone.
    pub(super) fn piece_drag_input(
        &mut self,
        ui: &egui::Ui,
        response: &egui::Response,
        screen: &Screen,
        grab: Option<Vec3>,
    ) -> (bool, Option<PieceDrag>) {
        if self.piece_grab.is_none()
            && response.drag_started_by(egui::PointerButton::Primary)
            && !ui.input(|input| input.modifiers.alt)
            && let Some(from) = grab
        {
            self.piece_grab = Some((from, from));
        }
        let Some((from, last)) = self.piece_grab else {
            return (false, None);
        };
        let (down, escape, pointer) = ui.input(|input| {
            (
                input.pointer.primary_down(),
                input.key_pressed(egui::Key::Escape),
                input.pointer.latest_pos(),
            )
        });
        let to = pointer
            .and_then(|pointer| on_level(screen.ray(pointer), from.y))
            .unwrap_or(last);
        // Escape puts them back where they started.
        let to = if escape { from } else { to };
        let done = !down || escape;
        self.piece_grab = (!done).then_some((from, to));
        ui.ctx().request_repaint();
        (true, Some(PieceDrag { from, to, done }))
    }
}

/// The blue boxes round the selected pieces (up to
/// [`plants::MAX_PLANT_BOXES`] of them).
pub(super) fn paint_piece_boxes(
    ui: &egui::Ui,
    rect: egui::Rect,
    screen: &Screen,
    world: &World,
    pieces: &[InstanceId],
) {
    if pieces.is_empty() {
        return;
    }
    let painter = ui.painter_at(rect);
    let glow = egui::Stroke::new(SELECTION_WIDTH + 3.0, SELECTION_COLOR.gamma_multiply(0.25));
    let stroke = egui::Stroke::new(SELECTION_WIDTH, SELECTION_COLOR);
    for &piece in pieces.iter().take(plants::MAX_PLANT_BOXES) {
        let Some(edges) = axcenity_scene::part_box_edges(world, piece) else {
            continue;
        };
        let lines: Vec<_> = edges
            .into_iter()
            .filter_map(|(a, b)| screen.line(a, b))
            .collect();
        for line in &lines {
            painter.line_segment(*line, glow);
        }
        for line in &lines {
            painter.line_segment(*line, stroke);
        }
    }
}
